#!/bin/bash
# Reload claude-tmux in ct-test session
SESSION="ct-test"

tmux send-keys -t "$SESSION" 'q'
sleep 0.3
tmux send-keys -t "$SESSION" './target/release/claude-tmux' Enter
sleep 2
tmux capture-pane -t "$SESSION" -p
