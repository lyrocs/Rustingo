//! PCF85063 RTC Driver
//!
//! Real-time clock driver for spaced repetition day tracking.
//! Uses I2C communication at address 0x51.

use esp_idf_svc::hal::i2c::I2cDriver;
use std::error::Error;
use std::fmt;

/// PCF85063 I2C Address
pub const PCF85063_ADDRESS: u8 = 0x51;

// Register addresses
const REG_SECONDS: u8 = 0x04;
const REG_MINUTES: u8 = 0x05;
const REG_HOURS: u8 = 0x06;
const REG_DAYS: u8 = 0x07;
const REG_WEEKDAYS: u8 = 0x08;
const REG_MONTHS: u8 = 0x09;
const REG_YEARS: u8 = 0x0A;

/// Epoch for day number calculation (January 1, 2024)
const EPOCH_YEAR: u16 = 2024;

/// RTC driver errors
#[derive(Debug)]
pub enum RtcError {
    I2cError(String),
    InvalidData(String),
}

impl fmt::Display for RtcError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RtcError::I2cError(msg) => write!(f, "I2C Error: {}", msg),
            RtcError::InvalidData(msg) => write!(f, "Invalid Data: {}", msg),
        }
    }
}

impl Error for RtcError {}

/// PCF85063 RTC Driver
pub struct Pcf85063Driver {
    address: u8,
}

impl Default for Pcf85063Driver {
    fn default() -> Self {
        Self::new()
    }
}

impl Pcf85063Driver {
    /// Create a new PCF85063 driver
    pub fn new() -> Self {
        Self {
            address: PCF85063_ADDRESS,
        }
    }

    /// Convert BCD to binary
    fn bcd_to_bin(bcd: u8) -> u8 {
        (bcd & 0x0F) + ((bcd >> 4) * 10)
    }

    /// Convert binary to BCD
    fn bin_to_bcd(bin: u8) -> u8 {
        ((bin / 10) << 4) | (bin % 10)
    }

    /// Read a register from the RTC
    fn read_register(&self, i2c: &mut I2cDriver, register: u8) -> Result<u8, RtcError> {
        let mut buf = [0u8; 1];
        i2c.write_read(self.address, &[register], &mut buf, 1000)
            .map_err(|e| RtcError::I2cError(format!("Read register 0x{:02X} failed: {:?}", register, e)))?;
        Ok(buf[0])
    }

    /// Write a register to the RTC
    fn write_register(&self, i2c: &mut I2cDriver, register: u8, value: u8) -> Result<(), RtcError> {
        i2c.write(self.address, &[register, value], 1000)
            .map_err(|e| RtcError::I2cError(format!("Write register 0x{:02X} failed: {:?}", register, e)))?;
        Ok(())
    }

    /// Get the current date from the RTC
    /// Returns (year, month, day) where year is full year (e.g., 2024)
    pub fn get_date(&self, i2c: &mut I2cDriver) -> Result<(u16, u8, u8), RtcError> {
        let day = Self::bcd_to_bin(self.read_register(i2c, REG_DAYS)? & 0x3F);
        let month = Self::bcd_to_bin(self.read_register(i2c, REG_MONTHS)? & 0x1F);
        let year_offset = Self::bcd_to_bin(self.read_register(i2c, REG_YEARS)?);
        let year = 2000 + year_offset as u16;

        if day == 0 || day > 31 || month == 0 || month > 12 {
            return Err(RtcError::InvalidData(format!(
                "Invalid date: {}-{:02}-{:02}", year, month, day
            )));
        }

        Ok((year, month, day))
    }

    /// Get the current time from the RTC
    /// Returns (hours, minutes, seconds)
    pub fn get_time(&self, i2c: &mut I2cDriver) -> Result<(u8, u8, u8), RtcError> {
        let seconds = Self::bcd_to_bin(self.read_register(i2c, REG_SECONDS)? & 0x7F);
        let minutes = Self::bcd_to_bin(self.read_register(i2c, REG_MINUTES)? & 0x7F);
        let hours = Self::bcd_to_bin(self.read_register(i2c, REG_HOURS)? & 0x3F);

        Ok((hours, minutes, seconds))
    }

    /// Set the date on the RTC
    pub fn set_date(&self, i2c: &mut I2cDriver, year: u16, month: u8, day: u8) -> Result<(), RtcError> {
        if day == 0 || day > 31 || month == 0 || month > 12 {
            return Err(RtcError::InvalidData(format!(
                "Invalid date: {}-{:02}-{:02}", year, month, day
            )));
        }

        let year_offset = if year >= 2000 { (year - 2000) as u8 } else { 0 };

        self.write_register(i2c, REG_DAYS, Self::bin_to_bcd(day))?;
        self.write_register(i2c, REG_MONTHS, Self::bin_to_bcd(month))?;
        self.write_register(i2c, REG_YEARS, Self::bin_to_bcd(year_offset))?;

        // Calculate weekday (Zeller's algorithm simplified)
        let weekday = self.calculate_weekday(year, month, day);
        self.write_register(i2c, REG_WEEKDAYS, weekday)?;

        log::info!("RTC date set to: {}-{:02}-{:02}", year, month, day);
        Ok(())
    }

    /// Set the time on the RTC
    pub fn set_time(&self, i2c: &mut I2cDriver, hours: u8, minutes: u8, seconds: u8) -> Result<(), RtcError> {
        if hours > 23 || minutes > 59 || seconds > 59 {
            return Err(RtcError::InvalidData(format!(
                "Invalid time: {:02}:{:02}:{:02}", hours, minutes, seconds
            )));
        }

        self.write_register(i2c, REG_SECONDS, Self::bin_to_bcd(seconds))?;
        self.write_register(i2c, REG_MINUTES, Self::bin_to_bcd(minutes))?;
        self.write_register(i2c, REG_HOURS, Self::bin_to_bcd(hours))?;

        log::info!("RTC time set to: {:02}:{:02}:{:02}", hours, minutes, seconds);
        Ok(())
    }

    /// Calculate weekday from date (0=Sunday, 6=Saturday)
    fn calculate_weekday(&self, year: u16, month: u8, day: u8) -> u8 {
        let y = year as i32;
        let m = month as i32;
        let d = day as i32;

        // Zeller's congruence
        let (y, m) = if m < 3 { (y - 1, m + 12) } else { (y, m) };
        let k = y % 100;
        let j = y / 100;

        let h = (d + (13 * (m + 1)) / 5 + k + k / 4 + j / 4 - 2 * j) % 7;
        // Convert Zeller's result (0=Saturday) to standard (0=Sunday)
        ((h + 6) % 7) as u8
    }

    /// Get day number since epoch (January 1, 2024 = day 0)
    /// Used for spaced repetition scheduling
    pub fn get_day_number(&self, i2c: &mut I2cDriver) -> Result<u32, RtcError> {
        let (year, month, day) = self.get_date(i2c)?;
        Ok(Self::date_to_day_number(year, month, day))
    }

    /// Convert a date to day number since epoch
    pub fn date_to_day_number(year: u16, month: u8, day: u8) -> u32 {
        let mut total_days: u32 = 0;

        // Add days for complete years since epoch
        for y in EPOCH_YEAR..year {
            total_days += if Self::is_leap_year(y) { 366 } else { 365 };
        }

        // Add days for complete months in current year
        let days_in_months = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
        for m in 1..month {
            total_days += days_in_months[(m - 1) as usize] as u32;
            if m == 2 && Self::is_leap_year(year) {
                total_days += 1;
            }
        }

        // Add days in current month
        total_days += (day - 1) as u32;

        total_days
    }

    /// Check if a year is a leap year
    fn is_leap_year(year: u16) -> bool {
        (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0)
    }

    /// Convert day number back to date
    pub fn day_number_to_date(day_number: u32) -> (u16, u8, u8) {
        let mut remaining = day_number;
        let mut year = EPOCH_YEAR;

        // Find the year
        loop {
            let days_in_year = if Self::is_leap_year(year) { 366 } else { 365 };
            if remaining < days_in_year {
                break;
            }
            remaining -= days_in_year;
            year += 1;
        }

        // Find the month
        let days_in_months = [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
        let mut month = 1u8;
        for (i, &days) in days_in_months.iter().enumerate() {
            let mut days = days as u32;
            if i == 1 && Self::is_leap_year(year) {
                days += 1;
            }
            if remaining < days {
                break;
            }
            remaining -= days;
            month += 1;
        }

        let day = (remaining + 1) as u8;
        (year, month, day)
    }

    /// Initialize the RTC (check if it's running)
    pub fn initialize(&self, i2c: &mut I2cDriver) -> Result<(), RtcError> {
        log::info!("Initializing PCF85063 RTC at address 0x{:02X}...", self.address);

        // Read seconds register - bit 7 (OS flag) indicates oscillator stopped
        let seconds = self.read_register(i2c, REG_SECONDS)?;
        if seconds & 0x80 != 0 {
            log::warn!("RTC oscillator was stopped - clock may need to be set");
            // Clear the OS flag by writing the seconds value
            self.write_register(i2c, REG_SECONDS, seconds & 0x7F)?;
        }

        match self.get_date(i2c) {
            Ok((year, month, day)) => {
                log::info!("RTC date: {}-{:02}-{:02}", year, month, day);
            }
            Err(e) => {
                log::warn!("RTC date not set or invalid: {:?}", e);
                log::info!("Setting default date to 2024-01-01");
                self.set_date(i2c, 2024, 1, 1)?;
            }
        }

        match self.get_time(i2c) {
            Ok((hours, minutes, seconds)) => {
                log::info!("RTC time: {:02}:{:02}:{:02}", hours, minutes, seconds);
            }
            Err(e) => {
                log::warn!("RTC time read failed: {:?}", e);
            }
        }

        log::info!("PCF85063 RTC initialized successfully!");
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_day_number_conversion() {
        // January 1, 2024 should be day 0
        assert_eq!(Pcf85063Driver::date_to_day_number(2024, 1, 1), 0);

        // January 2, 2024 should be day 1
        assert_eq!(Pcf85063Driver::date_to_day_number(2024, 1, 2), 1);

        // February 1, 2024 should be day 31
        assert_eq!(Pcf85063Driver::date_to_day_number(2024, 2, 1), 31);

        // January 1, 2025 should be day 366 (2024 is leap year)
        assert_eq!(Pcf85063Driver::date_to_day_number(2025, 1, 1), 366);

        // Round-trip test
        let day = 100;
        let (y, m, d) = Pcf85063Driver::day_number_to_date(day);
        assert_eq!(Pcf85063Driver::date_to_day_number(y, m, d), day);
    }

    #[test]
    fn test_bcd_conversion() {
        assert_eq!(Pcf85063Driver::bcd_to_bin(0x12), 12);
        assert_eq!(Pcf85063Driver::bcd_to_bin(0x59), 59);
        assert_eq!(Pcf85063Driver::bin_to_bcd(12), 0x12);
        assert_eq!(Pcf85063Driver::bin_to_bcd(59), 0x59);
    }
}
