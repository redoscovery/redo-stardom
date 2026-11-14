#!/bin/bash
# Double-click to play: builds the release game if needed, then runs it from
# the repo root (the game reads data/, assets/, config/ and saves/ from there).
cd "$(dirname "$0")" || exit 1
export PATH="$HOME/.cargo/bin:$PATH"
echo "Building REDÓ Stardom (the first build takes a few minutes)..."
cargo build --release -p redo-stardom || { read -r -p "Build failed. Press Enter to close."; exit 1; }
./target/release/redo-stardom
