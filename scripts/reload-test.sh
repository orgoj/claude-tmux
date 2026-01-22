#!/bin/bash
# Reload claude-tmux in ct-test session
SESSION="ct-test"

# Kill any running process (Ctrl+C)
tmux send-keys -t "$SESSION" C-c
sleep 0.2

# Clear any input on the line (Ctrl+U)
tmux send-keys -t "$SESSION" C-u
sleep 0.1

# Start claude-tmux
tmux send-keys -t "$SESSION" './target/release/claude-tmux' Enter
sleep 2
tmux capture-pane -t "$SESSION" -p
