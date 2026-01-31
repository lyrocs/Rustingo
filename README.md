# Rustingo - ESP32-C6 Spaced Repetition Learning Device

A spaced repetition learning device for ESP32-C6 with 1.8" AMOLED display, implementing the SM-2 algorithm for optimal learning intervals.

## Hardware

- **Board**: ESP32-C6 (Waveshare ESP32-C6-Touch-LCD-1.83)
- **Display**: 1.83" ST7789P LCD (240x284, RGB565)
- **Touch**: CST816D capacitive touch controller
- **Storage**: SD card (FAT32)
- **RTC**: PCF85063 (I2C address 0x51) for day tracking
- **Buttons**: BOOT (GPIO9), PWR (GPIO18)

## Features

- **Spaced Repetition**: SM-2 algorithm for optimal review scheduling
- **Day Tracking**: RTC-based calendar tracking for review intervals
- **Categories**: Organize questions by topic (Rust, Spanish, etc.)
- **Levels**: Progressive difficulty within each category
- **Progress Tracking**: Per-question statistics saved to SD card
- **Session Stats**: Accuracy tracking and performance feedback

## Controls

| Input | Action |
|-------|--------|
| BOOT Button | Cycle through options (categories, levels, answers) |
| Touch | Confirm selection |
| Swipe Left | Back navigation |
| PWR Button | Toggle screen on/off |

## Navigation Flow

```
Home (Category List)
  ↓ (Touch on category)
Level Select
  ↓ (Touch on level)
Quiz (Question + 4 Answers)
  ↓ (Touch to submit answer)
Result (Correct/Wrong + Explanation)
  ↓ (Touch to continue)
Quiz (Next Question) or Summary
  ↓ (Touch on summary)
Home
```

## SD Card Structure

```
sdcard/
├── CATEGORY.JSN           # Category definitions
├── rust/
│   ├── LEVEL1.JSN        # Rust basics questions
│   ├── LEVEL2.JSN        # Rust ownership questions
│   └── PROGRESS.JSN      # User progress (auto-saved)
└── spanish/
    ├── LEVEL1.JSN        # Spanish greetings
    └── PROGRESS.JSN      # User progress (auto-saved)
```

### File Format (8.3 FAT32)

All JSON files use uppercase 8.3 filenames for FAT32 compatibility:
- `categories.json` → `CATEGORY.JSN`
- `level1.json` → `LEVEL1.JSN`
- `progress.json` → `PROGRESS.JSN`

### Category File (`CATEGORY.JSN`)

```json
[
  {
    "id": "rust",
    "name": "Rust Programming",
    "levels": [
      { "id": 1, "name": "Basics", "file": "rust/level1.json" },
      { "id": 2, "name": "Ownership", "file": "rust/level2.json" }
    ]
  }
]
```

### Questions File (`rust/LEVEL1.JSN`)

```json
{
  "questions": [
    {
      "id": 1,
      "text": "What keyword declares an immutable variable?",
      "answers": ["let", "var", "const", "mut"],
      "correct": 0,
      "explanation": "In Rust, 'let' declares a variable. By default, variables are immutable."
    }
  ]
}
```

### Progress File (`rust/PROGRESS.JSN`)

```json
{
  "stats": {
    "1": {
      "easiness": 2.5,
      "interval": 6,
      "repetitions": 2,
      "next_review": 45
    }
  },
  "last_study_day": 44
}
```

## Spaced Repetition (SM-2 Algorithm)

The app uses the SuperMemo 2 algorithm to schedule reviews:

- **Quality Ratings**:
  - 5 = Perfect (< 3 seconds)
  - 4 = Correct (3-8 seconds)
  - 3 = Correct (> 8 seconds)
  - 1 = Wrong

- **Intervals**:
  - First repetition: 1 day
  - Second repetition: 6 days
  - Subsequent: interval × easiness factor

- **Easiness Factor**: Starts at 2.5, adjusted based on performance

## Setup and Prerequisites

### Quick Setup (Automated)

Run the setup script to automatically install all dependencies:

```bash
./setup.sh
```

This will install:
- `espup` (ESP Rust installer)
- ESP Rust toolchain (including `riscv32imac-esp-espidf` target)
- `espflash` (for flashing the device)

### Manual Setup

If you prefer to install manually:

#### 1. Install ESP Rust Toolchain

The ESP32-C6 requires the ESP-IDF Rust toolchain. Install it using `espup`:

```bash
# Install espup if you don't have it
cargo install espup

# Install the ESP Rust toolchain (includes riscv32imac-esp-espidf target)
espup install

# Source the environment variables (run this in every new terminal)
# On macOS/Linux:
source $HOME/export-esp.sh
# On Windows:
%USERPROFILE%\export-esp.ps1
```

**Note**: You need to source the `export-esp.sh` file in every terminal session where you want to build ESP projects.

### 2. Install espflash (Optional but Recommended)

```bash
cargo install espflash
```

### 3. Prepare SD Card

1. Format an SD card as **FAT32**
2. Copy the contents of the `sdcard/` directory to the root of the SD card
3. Insert the SD card into the ESP32-C6 device

## Building and Flashing

### Build the Project

```bash
cd rustingo

# Make sure you've sourced the ESP environment first!
source $HOME/export-esp.sh

# Build for release (optimized for size and speed)
cargo build --release
```

### Flash to Device

**Option 1: Using cargo run** (recommended)
```bash
cargo run --release
```

**Option 2: Using espflash directly**
```bash
espflash flash target/riscv32imac-esp-espidf/release/rustingo --monitor
```

**Option 3: Flash with specific bootloader and partition table**
```bash
espflash flash \
  --bootloader target/riscv32imac-esp-espidf/release/bootloader.bin \
  --partition-table target/riscv32imac-esp-espidf/release/partition-table.bin \
  target/riscv32imac-esp-espidf/release/rustingo \
  --monitor
```

### Troubleshooting

**Error: "can't find crate for `core`"**
- Make sure you've installed the ESP toolchain: `espup install`
- Make sure you've sourced the environment: `source $HOME/export-esp.sh`

**Error: "No serial ports found"**
- Check USB connection to ESP32-C6
- On Linux, you may need to add your user to the `dialout` group: `sudo usermod -a -G dialout $USER`
- On macOS, install the USB-UART driver if needed

**SD Card not detected**
- Ensure SD card is formatted as FAT32
- Check SD card is properly inserted
- Verify SD card is not write-protected

## Project Structure

```
src/
├── main.rs              # Entry point, hardware init
├── display/             # ST7789P and CST816D drivers
├── drivers/             # TCA9554, SD CS pin, PCF85063 RTC
├── domain/              # Core learning logic
│   ├── category.rs      # Category and Level models
│   ├── question.rs      # Question model
│   ├── progress.rs      # Progress tracking
│   ├── spaced_repetition.rs  # SM-2 algorithm
│   └── quiz_session.rs  # Quiz state machine
├── data/                # SD card data loading
├── ecs/                 # Bevy ECS resources
├── systems/             # ECS systems (input, render, autosave)
├── ui/                  # UI rendering and colors
├── input_thread.rs      # Core 0 input polling
└── sdcard.rs            # SD card file operations
```

## Memory Usage

- **Display Framebuffer**: 132 KB (240×284×2 bytes, RGB565)
- **Questions**: Loaded on-demand per level
- **Progress**: Loaded per category
- **Total RAM**: ~180 KB for typical usage

## Day Number Tracking

The RTC tracks calendar days since epoch (January 1, 2024 = day 0) for spaced repetition scheduling. If RTC is not available or fails to initialize, day tracking falls back to day 0.

## Auto-Save

Progress is automatically saved every 30 seconds and when returning to the home screen.

## License

MIT License

## Author

Built with Rust 🦀 and the ESP-IDF framework.
