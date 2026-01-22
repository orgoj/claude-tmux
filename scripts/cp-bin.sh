#!/bin/bash
# Script to install claude-tmux binary to ~/bin after approval
set -e

SOURCE="target/release/claude-tmux"
DEST="$HOME/bin/claude-tmux"

if [ ! -f "$SOURCE" ]; then
    echo "Error: $SOURCE not found. Run 'cargo build --release' first."
    exit 1
fi

cp "$SOURCE" "$DEST"
echo "Installed: $DEST"
ls -la "$DEST"
