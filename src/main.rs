//! Rustingo - ESP32-C6 Spaced Repetition Learning Device
//!
//! A learning device using spaced repetition (SM-2 algorithm) with:
//! - 1.8" AMOLED display (ST7789P)
//! - Touch input (CST816D)
//! - BOOT button for cycling options
//! - SD card for content storage
//! - RTC for day tracking

mod data;
mod display;
mod domain;
mod drivers;
mod ecs;
mod input_thread;
mod sdcard;
mod systems;
mod ui;

use bevy_ecs::prelude::*;
use crossbeam_channel::unbounded;
use data::DataLoader;
use display::{ColorMode, Cst816dDriver, St7789pDriver, CST816D_DEVICE_ADDRESS, LCD_H_RES, LCD_V_RES};
use drivers::Pcf85063Driver;
use ecs::resources::{AppState, DisplayResource, InputEventChannel, PendingInputEvents, SharedI2cResource, SdCardWrapper};
use esp_idf_svc::hal::{
    gpio::PinDriver,
    i2c::{I2cConfig, I2cDriver},
    peripherals::Peripherals,
    spi::{config::{Config as SpiConfig, DriverConfig}, Dma, SpiDeviceDriver, SpiDriver},
    units::Hertz,
};
use std::thread;
use std::time::Duration;
use systems::{autosave_system, input_system, render_system, AutoSaveState};

/// Initialize the shared SPI bus for display and SD card
fn init_shared_spi_bus(
    spi2: impl esp_idf_svc::hal::peripheral::Peripheral<P = esp_idf_svc::hal::spi::SPI2> + 'static,
    sck: impl esp_idf_svc::hal::peripheral::Peripheral<P = esp_idf_svc::hal::gpio::Gpio1> + 'static,
    mosi: impl esp_idf_svc::hal::peripheral::Peripheral<P = esp_idf_svc::hal::gpio::Gpio2> + 'static,
    miso: impl esp_idf_svc::hal::peripheral::Peripheral<P = esp_idf_svc::hal::gpio::Gpio16> + 'static,
) -> Result<&'static SpiDriver<'static>, Box<dyn std::error::Error>> {
    log::info!("Initializing shared SPI bus (SCK=GPIO1, MOSI=GPIO2, MISO=GPIO16)...");

    let driver_config = DriverConfig::new().dma(Dma::Auto(4096));
    let spi_driver = SpiDriver::new::<esp_idf_svc::hal::spi::SPI2>(
        spi2,
        sck,
        mosi,
        Some(miso),
        &driver_config,
    )?;

    let spi_driver_static: &'static SpiDriver<'static> = Box::leak(Box::new(spi_driver));

    log::info!("Shared SPI bus initialized");
    Ok(spi_driver_static)
}

/// Initialize the display using the shared SPI bus
fn init_display(
    spi_bus: &'static SpiDriver<'static>,
    cs: impl esp_idf_svc::hal::peripheral::Peripheral<P = esp_idf_svc::hal::gpio::Gpio5> + 'static,
    dc: impl esp_idf_svc::hal::peripheral::Peripheral<P = esp_idf_svc::hal::gpio::Gpio3> + 'static,
    rst: impl esp_idf_svc::hal::peripheral::Peripheral<P = esp_idf_svc::hal::gpio::Gpio4> + 'static,
    backlight: impl esp_idf_svc::hal::peripheral::Peripheral<P = esp_idf_svc::hal::gpio::Gpio6> + 'static,
) -> Result<St7789pDriver<'static>, Box<dyn std::error::Error>> {
    log::info!("Initializing display on shared SPI bus...");

    let spi_config = SpiConfig::new().baudrate(Hertz(40_000_000));
    let spi_device = SpiDeviceDriver::new(spi_bus, Some(cs), &spi_config)?;

    log::info!("Display SPI device initialized at 40MHz");

    let dc_pin = PinDriver::output(dc)?;
    let rst_pin = PinDriver::output(rst)?;

    let mut bl_pin = PinDriver::output(backlight)?;
    bl_pin.set_high()?;
    log::info!("Backlight pin (GPIO6) initialized");

    log::info!("Initializing ST7789P display driver (RGB565 mode)...");
    let mut display = St7789pDriver::new(
        spi_device,
        dc_pin,
        rst_pin,
        LCD_H_RES,
        LCD_V_RES,
        ColorMode::Rgb565,
    )?;
    display.initialize(ColorMode::Rgb565)?;

    display.set_backlight_pin(bl_pin);

    log::info!("Display initialized successfully!");

    Ok(display)
}

/// Initialize SD card using the shared SPI bus
fn init_sd_card(
    spi_bus: &'static SpiDriver<'static>,
    cs: impl esp_idf_svc::hal::peripheral::Peripheral<P = esp_idf_svc::hal::gpio::Gpio17> + 'static,
) -> Result<SdCardWrapper, Box<dyn std::error::Error>> {
    log::info!("Initializing SD card on shared SPI bus (CS=GPIO17)...");

    let spi_config = SpiConfig::new().baudrate(Hertz(20_000_000));
    let spi_device = SpiDeviceDriver::new(spi_bus, Some(cs), &spi_config)?;

    log::info!("SD card SPI device created at 20MHz");

    let sd_resource = sdcard::SdCardResource::new(spi_device)?;
    log::info!("SD card initialized successfully!");

    Ok(SdCardWrapper::new(Box::new(sd_resource)))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Initialize system services
    esp_idf_svc::sys::link_patches();
    esp_idf_svc::log::EspLogger::initialize_default();

    log::info!("=== Rustingo - Spaced Repetition Learning Device ===");
    log::info!("ESP32-C6 with 1.83\" LCD Display (ST7789P)");

    let peripherals = Peripherals::take()?;

    // Initialize I2C for touch controller and RTC
    log::info!("Initializing I2C...");
    let i2c_config = I2cConfig::new().baudrate(Hertz(400_000));
    let mut i2c = I2cDriver::new(
        peripherals.i2c0,
        peripherals.pins.gpio7, // SDA
        peripherals.pins.gpio8, // SCL
        &i2c_config,
    )?;

    // Initialize shared SPI bus for display and SD card
    log::info!("Initializing shared SPI bus...");
    let spi_bus = init_shared_spi_bus(
        peripherals.spi2,
        peripherals.pins.gpio1,
        peripherals.pins.gpio2,
        peripherals.pins.gpio16,
    )?;

    // Initialize display on the shared SPI bus
    log::info!("Initializing display...");
    let display = init_display(
        spi_bus,
        peripherals.pins.gpio5,
        peripherals.pins.gpio3,
        peripherals.pins.gpio4,
        peripherals.pins.gpio6,
    )?;

    // Initialize touch controller
    log::info!("Initializing CST816D touch controller...");
    let mut touch = Cst816dDriver::new(CST816D_DEVICE_ADDRESS);
    touch.initialize(&mut i2c)?;
    log::info!("Touch controller initialized successfully!");

    // Initialize RTC
    log::info!("Initializing PCF85063 RTC...");
    let rtc = Pcf85063Driver::new();
    match rtc.initialize(&mut i2c) {
        Ok(_) => {
            log::info!("RTC initialized successfully!");
        }
        Err(e) => {
            log::warn!("RTC initialization failed: {:?}", e);
            log::warn!("Day tracking will be simulated");
        }
    }

    // Get current day number from RTC (or use default)
    let today = rtc.get_day_number(&mut i2c).unwrap_or_else(|e| {
        log::warn!("Failed to read RTC day: {:?}, using day 0", e);
        0
    });
    log::info!("Current day number: {}", today);

    // Initialize buttons
    log::info!("Initializing buttons...");
    let boot_pin = PinDriver::input(peripherals.pins.gpio9)?;
    log::info!("Boot button on GPIO9 initialized");

    let pwr_pin = PinDriver::input(peripherals.pins.gpio18)?;
    log::info!("PWR button on GPIO18 initialized");
    log::info!("Buttons initialized successfully!");

    // Leak I2C driver to make it 'static for input thread sharing
    log::info!("Setting up shared I2C for input thread...");
    let i2c_static: &'static mut I2cDriver<'static> = Box::leak(Box::new(i2c));

    unsafe {
        drivers::sd_cs_pin::init_sd_i2c(i2c_static);
    }
    log::info!("Shared I2C configured for input thread");

    // Initialize SD card on the shared SPI bus
    log::info!("Initializing SD card...");
    let mut sd_card_wrapper = match init_sd_card(spi_bus, peripherals.pins.gpio17) {
        Ok(wrapper) => {
            log::info!("SD card mounted successfully");
            Some(wrapper)
        }
        Err(e) => {
            log::warn!("Failed to initialize SD card: {:?}", e);
            log::warn!("Using default content. Insert SD card to load custom content.");
            None
        }
    };

    // Load categories from SD card or use defaults
    log::info!("Loading categories...");
    let categories = if let Some(ref mut sd_wrapper) = sd_card_wrapper {
        DataLoader::load_categories(sd_wrapper)
            .unwrap_or_else(|e| {
                log::warn!("Failed to load categories: {:?}, using defaults", e);
                DataLoader::create_default_categories()
            })
    } else {
        DataLoader::create_default_categories()
    };
    log::info!("Loaded {} categories", categories.len());

    // Load progress for all categories
    log::info!("Loading progress...");
    let progress = if let Some(ref mut sd_wrapper) = sd_card_wrapper {
        DataLoader::load_all_progress(sd_wrapper, &categories)
    } else {
        std::collections::HashMap::new()
    };
    log::info!("Progress loaded for {} categories", progress.len());

    // Create input event channel
    let (input_sender, input_receiver) = unbounded();

    // Spawn input polling thread
    log::info!("Starting input thread on Core 0");
    let _input_thread = input_thread::spawn_input_thread(
        boot_pin,
        pwr_pin,
        touch,
        input_sender,
    );
    log::info!("Input thread spawned");

    // Create ECS World
    let mut world = World::new();

    // Insert resources
    let mut app_state = AppState::default();
    app_state.categories = categories;
    app_state.progress = progress;
    app_state.today = today;
    world.insert_resource(app_state);

    world.insert_resource(AutoSaveState::default());

    world.insert_resource(InputEventChannel {
        receiver: input_receiver,
    });

    world.insert_resource(PendingInputEvents::default());

    // Insert non-send resources
    world.insert_non_send_resource(DisplayResource { display });
    world.insert_non_send_resource(SharedI2cResource);

    if let Some(sd_wrapper) = sd_card_wrapper {
        world.insert_non_send_resource(sd_wrapper);
    }

    // Create schedule and add systems
    let mut schedule = Schedule::default();

    schedule.add_systems((
        input_system,
        render_system,
        autosave_system,
    ));

    log::info!("Rustingo ready!");
    log::info!("Controls:");
    log::info!("  BOOT button: Cycle through options");
    log::info!("  Touch: Confirm selection");
    log::info!("  Swipe Left: Back navigation");
    log::info!("  PWR button: Toggle screen on/off");

    // Main ECS loop
    loop {
        schedule.run(&mut world);

        // Control frame rate (~60 FPS)
        thread::sleep(Duration::from_millis(16));
    }
}
