# Quick Setup Guide

## First Time Setup

### 1. Install ESP Rust Toolchain

```bash
# Install espup
cargo install espup

# Install ESP toolchain (takes a few minutes)
espup install
```

### 2. Source Environment (Required for Every Terminal Session)

**macOS/Linux:**
```bash
source $HOME/export-esp.sh
```

**Windows:**
```powershell
%USERPROFILE%\export-esp.ps1
```

💡 **Tip**: Add this to your shell profile (`.bashrc`, `.zshrc`) to auto-source:
```bash
# Add to ~/.zshrc or ~/.bashrc
alias esp-env='source $HOME/export-esp.sh'
```

### 3. Install espflash

```bash
cargo install espflash
```

### 4. Prepare SD Card

1. Format SD card as **FAT32**
2. Copy `sdcard/*` to SD card root
3. Insert into ESP32-C6

## Building and Flashing

```bash
# Navigate to project
cd /Users/lyrocs/Desktop/projects/Rusty/rustingo

# Source ESP environment (if not done already)
source $HOME/export-esp.sh

# Build and flash
cargo run --release
```

That's it! The device will boot and show the category selection screen.

## Verify Installation

Check if ESP toolchain is installed:

```bash
# Should show ESP toolchain info
rustc --print target-list | grep esp
```

You should see targets like:
- `riscv32imac-esp-espidf`
- `riscv32imc-esp-espidf`
- `xtensa-esp32-espidf`
- etc.

## Common Issues

### "can't find crate for `core`"
→ You forgot to source the environment: `source $HOME/export-esp.sh`

### "espup: command not found"
→ Install it first: `cargo install espup`

### "No serial ports found"
→ Check USB cable and device connection

### Build takes forever
→ First build downloads ESP-IDF (~5-10 minutes). Subsequent builds are fast.

## Next Steps

After successful flash:
1. The device boots and shows "RUSTINGO" home screen
2. Use BOOT button to cycle through categories
3. Touch screen to select
4. Start learning! 🎓

## Environment Variables Set by export-esp.sh

When you source `export-esp.sh`, it sets:
- `LIBCLANG_PATH` - For bindgen
- `PATH` - Adds ESP tools
- `RUSTUP_TOOLCHAIN` - Uses ESP Rust fork
- And other ESP-IDF related variables

This is why you need to source it in every terminal session.
