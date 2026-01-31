#!/bin/bash
# Build script with ESP environment

# Source ESP environment
source $HOME/export-esp.sh

# Build the project
cargo build --release
