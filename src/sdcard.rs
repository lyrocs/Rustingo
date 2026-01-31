//! SD Card Support Module
//!
//! Provides SD card initialization and file operations for ESP32-C6.

use embedded_hal::delay::DelayNs;
use embedded_sdmmc::{TimeSource, Timestamp, VolumeIdx, VolumeManager};
use std::error::Error;

/// Trait for SD card operations (for type erasure in ECS)
pub trait SdCardOps {
    fn is_mounted(&self) -> bool;
    fn save_to_file(&mut self, filename: &str, data: &str) -> Result<(), Box<dyn Error>>;
    fn load_from_file(&mut self, filename: &str) -> Result<String, Box<dyn Error>>;
    fn load_binary_file(&mut self, filename: &str) -> Result<Vec<u8>, Box<dyn Error>>;
    fn load_binary_range(&mut self, filename: &str, offset: u32, length: usize) -> Result<Vec<u8>, Box<dyn Error>>;
    fn file_exists(&mut self, filename: &str) -> bool;
}

/// Simple TimeSource implementation for SD card file timestamps
pub struct SimpleTimeSource;

impl TimeSource for SimpleTimeSource {
    fn get_timestamp(&self) -> Timestamp {
        match std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH) {
            Ok(duration) => {
                let secs = duration.as_secs();
                let year = ((secs / 31536000) + 1970) as u16;
                let year_since_1970 = (year - 1970) as u8;

                Timestamp {
                    year_since_1970,
                    zero_indexed_month: 0,
                    zero_indexed_day: 0,
                    hours: 0,
                    minutes: 0,
                    seconds: 0,
                }
            }
            Err(_) => Timestamp {
                year_since_1970: 55,
                zero_indexed_month: 0,
                zero_indexed_day: 0,
                hours: 12,
                minutes: 0,
                seconds: 0,
            },
        }
    }
}

/// Copy-able delay wrapper for FreeRtos
#[derive(Clone, Copy)]
pub struct FreeRtosDelay;

impl embedded_hal::delay::DelayNs for FreeRtosDelay {
    fn delay_ns(&mut self, ns: u32) {
        if ns >= 1_000_000 {
            let ms = ns / 1_000_000;
            esp_idf_svc::hal::delay::FreeRtos.delay_ms(ms);
        } else if ns >= 1_000 {
            let us = ns / 1_000;
            esp_idf_svc::hal::delay::FreeRtos.delay_us(us);
        } else if ns > 0 {
            esp_idf_svc::hal::delay::FreeRtos.delay_us(1);
        }
    }
}

/// SD card resource with concrete type
pub struct SdCardResource<DEV>
where
    DEV: embedded_hal::spi::SpiDevice,
{
    pub volume_mgr: VolumeManager<embedded_sdmmc::SdCard<DEV, FreeRtosDelay>, SimpleTimeSource, 4, 4, 1>,
    pub mounted: bool,
}

impl<DEV> SdCardResource<DEV>
where
    DEV: embedded_hal::spi::SpiDevice<Error: std::fmt::Debug>,
{
    /// Create a new SD card resource from an existing SPI device
    pub fn new(mut spi_device: DEV) -> Result<Self, Box<dyn Error>> {
        log::info!("Initializing SD card...");

        FreeRtosDelay.delay_ms(10);

        log::info!("Sending SD card wake-up clocks...");
        let dummy = [0xFF; 10];
        let _ = spi_device.write(&dummy);

        FreeRtosDelay.delay_ms(10);

        let delay = FreeRtosDelay;
        let sd_card = embedded_sdmmc::SdCard::new(spi_device, delay);

        match sd_card.num_bytes() {
            Ok(size) => {
                log::info!("SD card detected: {} MB", size / 1024 / 1024);
            }
            Err(e) => {
                log::error!("SD card not responding: {:?}", e);
                return Err(format!("SD card error: {:?}", e).into());
            }
        }

        let time_source = SimpleTimeSource;
        let volume_mgr = VolumeManager::new(sd_card, time_source);

        log::info!("SD card ready");

        Ok(Self {
            volume_mgr,
            mounted: true,
        })
    }
}

impl<DEV> SdCardOps for SdCardResource<DEV>
where
    DEV: embedded_hal::spi::SpiDevice<Error: std::fmt::Debug>,
{
    fn is_mounted(&self) -> bool {
        self.mounted
    }

    fn save_to_file(&mut self, filename: &str, data: &str) -> Result<(), Box<dyn Error>> {
        use embedded_sdmmc::Mode;

        log::info!("Saving to {}", filename);

        let mut volume = self.volume_mgr.open_volume(VolumeIdx(0))
            .map_err(|e| format!("Failed to open volume: {:?}", e))?;

        let mut root_dir = volume.open_root_dir()
            .map_err(|e| format!("Failed to open root directory: {:?}", e))?;

        let mut file = root_dir.open_file_in_dir(filename, Mode::ReadWriteCreateOrTruncate)
            .map_err(|e| format!("Failed to open file: {:?}", e))?;

        file.write(data.as_bytes())
            .map_err(|e| format!("Failed to write data: {:?}", e))?;

        log::info!("Saved {} bytes to {}", data.len(), filename);
        Ok(())
    }

    fn load_from_file(&mut self, filename: &str) -> Result<String, Box<dyn Error>> {
        use embedded_sdmmc::Mode;

        log::info!("Loading from {}", filename);

        let mut volume = self.volume_mgr.open_volume(VolumeIdx(0))
            .map_err(|e| format!("Failed to open volume: {:?}", e))?;

        let mut root_dir = volume.open_root_dir()
            .map_err(|e| format!("Failed to open root directory: {:?}", e))?;

        // Parse path for subdirectories
        let path = filename.trim_start_matches('/');
        let parts: Vec<&str> = path.split('/').collect();

        let mut buffer = Vec::new();
        let mut chunk = [0u8; 512];

        match parts.len() {
            1 => {
                let mut file = root_dir.open_file_in_dir(parts[0], Mode::ReadOnly)
                    .map_err(|e| format!("Failed to open file: {:?}", e))?;
                loop {
                    match file.read(&mut chunk) {
                        Ok(0) => break,
                        Ok(n) => buffer.extend_from_slice(&chunk[..n]),
                        Err(e) => return Err(format!("Failed to read file: {:?}", e).into()),
                    }
                }
            }
            2 => {
                let mut dir = root_dir.open_dir(parts[0])
                    .map_err(|e| format!("Failed to open directory: {:?}", e))?;
                let mut file = dir.open_file_in_dir(parts[1], Mode::ReadOnly)
                    .map_err(|e| format!("Failed to open file: {:?}", e))?;
                loop {
                    match file.read(&mut chunk) {
                        Ok(0) => break,
                        Ok(n) => buffer.extend_from_slice(&chunk[..n]),
                        Err(e) => return Err(format!("Failed to read file: {:?}", e).into()),
                    }
                }
            }
            _ => return Err("Path too deep".into()),
        }

        let data = String::from_utf8(buffer)
            .map_err(|e| format!("Invalid UTF-8: {:?}", e))?;

        log::info!("Loaded {} bytes from {}", data.len(), filename);
        Ok(data)
    }

    fn load_binary_file(&mut self, filename: &str) -> Result<Vec<u8>, Box<dyn Error>> {
        use embedded_sdmmc::Mode;

        log::info!("Loading binary file from {}", filename);

        let mut volume = self.volume_mgr.open_volume(VolumeIdx(0))
            .map_err(|e| format!("Failed to open volume: {:?}", e))?;

        let mut root_dir = volume.open_root_dir()
            .map_err(|e| format!("Failed to open root directory: {:?}", e))?;

        let path = filename.trim_start_matches('/');
        let parts: Vec<&str> = path.split('/').collect();

        let mut buffer = Vec::new();
        let mut chunk = [0u8; 2048];

        match parts.len() {
            1 => {
                let mut file = root_dir.open_file_in_dir(parts[0], Mode::ReadOnly)
                    .map_err(|e| format!("Failed to open file: {:?}", e))?;
                loop {
                    match file.read(&mut chunk) {
                        Ok(0) => break,
                        Ok(n) => buffer.extend_from_slice(&chunk[..n]),
                        Err(e) => return Err(format!("Failed to read file: {:?}", e).into()),
                    }
                }
            }
            2 => {
                let mut dir = root_dir.open_dir(parts[0])
                    .map_err(|e| format!("Failed to open directory: {:?}", e))?;
                let mut file = dir.open_file_in_dir(parts[1], Mode::ReadOnly)
                    .map_err(|e| format!("Failed to open file: {:?}", e))?;
                loop {
                    match file.read(&mut chunk) {
                        Ok(0) => break,
                        Ok(n) => buffer.extend_from_slice(&chunk[..n]),
                        Err(e) => return Err(format!("Failed to read file: {:?}", e).into()),
                    }
                }
            }
            _ => return Err("Path too deep".into()),
        }

        log::info!("Loaded {} bytes from binary file {}", buffer.len(), filename);
        Ok(buffer)
    }

    fn load_binary_range(&mut self, filename: &str, offset: u32, length: usize) -> Result<Vec<u8>, Box<dyn Error>> {
        use embedded_sdmmc::Mode;

        log::info!("Loading binary range from {} (offset: {}, length: {})", filename, offset, length);

        let mut volume = self.volume_mgr.open_volume(VolumeIdx(0))
            .map_err(|e| format!("Failed to open volume: {:?}", e))?;

        let mut root_dir = volume.open_root_dir()
            .map_err(|e| format!("Failed to open root directory: {:?}", e))?;

        let path = filename.trim_start_matches('/');
        let parts: Vec<&str> = path.split('/').collect();

        let read_range = |file: &mut embedded_sdmmc::File<_, _, _, _, _>| -> Result<Vec<u8>, Box<dyn Error>> {
            file.seek_from_start(offset)
                .map_err(|e| format!("Failed to seek: {:?}", e))?;

            let mut buffer = vec![0u8; length];
            let mut total_read = 0;

            while total_read < length {
                match file.read(&mut buffer[total_read..]) {
                    Ok(0) => {
                        buffer.truncate(total_read);
                        return Ok(buffer);
                    }
                    Ok(n) => total_read += n,
                    Err(e) => return Err(format!("Failed to read: {:?}", e).into()),
                }
            }

            Ok(buffer)
        };

        match parts.len() {
            1 => {
                let mut file = root_dir.open_file_in_dir(parts[0], Mode::ReadOnly)
                    .map_err(|e| format!("Failed to open file: {:?}", e))?;
                read_range(&mut file)
            }
            2 => {
                let mut dir = root_dir.open_dir(parts[0])
                    .map_err(|e| format!("Failed to open directory: {:?}", e))?;
                let mut file = dir.open_file_in_dir(parts[1], Mode::ReadOnly)
                    .map_err(|e| format!("Failed to open file: {:?}", e))?;
                read_range(&mut file)
            }
            _ => Err("Path too deep".into()),
        }
    }

    fn file_exists(&mut self, filename: &str) -> bool {
        use embedded_sdmmc::Mode;

        match self.volume_mgr.open_volume(VolumeIdx(0)) {
            Ok(mut volume) => {
                match volume.open_root_dir() {
                    Ok(mut root_dir) => {
                        root_dir.open_file_in_dir(filename, Mode::ReadOnly).is_ok()
                    }
                    Err(_) => false,
                }
            }
            Err(_) => false,
        }
    }
}

/// Get the default save file path
pub fn get_save_path() -> &'static str {
    "PROGRESS.JSN"
}
