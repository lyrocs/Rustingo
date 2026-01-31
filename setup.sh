#!/bin/bash
# Rustingo Setup Script
# Run this script to set up the ESP32 development environment

set -e  # Exit on error

echo "🚀 Rustingo ESP32-C6 Setup Script"
echo "================================"
echo ""

# Check if cargo is installed
if ! command -v cargo &> /dev/null; then
    echo "❌ Error: cargo not found. Please install Rust first:"
    echo "   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"
    exit 1
fi

echo "✓ Cargo found"

# Check if espup is installed
if ! command -v espup &> /dev/null; then
    echo "📦 Installing espup..."
    cargo install espup
    echo "✓ espup installed"
else
    echo "✓ espup already installed"
fi

# Check if ESP toolchain is installed
if [ ! -f "$HOME/export-esp.sh" ]; then
    echo "📦 Installing ESP Rust toolchain (this may take 5-10 minutes)..."
    espup install
    echo "✓ ESP toolchain installed"
else
    echo "✓ ESP toolchain already installed"
fi

# Source the environment
echo "🔧 Sourcing ESP environment..."
if [ -f "$HOME/export-esp.sh" ]; then
    source "$HOME/export-esp.sh"
    echo "✓ Environment sourced"
else
    echo "❌ Error: $HOME/export-esp.sh not found"
    exit 1
fi

# Check if espflash is installed
if ! command -v espflash &> /dev/null; then
    echo "📦 Installing espflash..."
    cargo install espflash
    echo "✓ espflash installed"
else
    echo "✓ espflash already installed"
fi

# Verify installation
echo ""
echo "🔍 Verifying installation..."
if rustc --print target-list | grep -q "riscv32imac-esp-espidf"; then
    echo "✓ ESP32-C6 target available"
else
    echo "❌ Error: ESP32-C6 target not found"
    exit 1
fi

echo ""
echo "✅ Setup complete!"
echo ""
echo "📝 Next steps:"
echo "   1. In EVERY new terminal, run: source \$HOME/export-esp.sh"
echo "   2. Prepare your SD card (format as FAT32, copy sdcard/* to root)"
echo "   3. Connect your ESP32-C6 device"
echo "   4. Run: cargo run --release"
echo ""
echo "💡 Tip: Add this to your ~/.zshrc or ~/.bashrc:"
echo "   alias esp-env='source \$HOME/export-esp.sh'"
echo ""
echo "📖 For more details, see SETUP.md"
