# claude-tmux Project

## Development

- NEVER auto-install binaries to ~/bin - create `cp-bin.sh` script instead, let user test and approve
- prefer incremental changes over big bang refactors
- keep plan files modified (uncommitted) for multi-session work
- clean up compiler warnings before considering work done
- build release version for testing

## Git

- commits: use emoji prefixes (♻️ refactor, 📝 docs, ✨ feat, 🐛 fix, 💄 style)
- remotes: use meaningful names (e.g., author name `nielsgroen`) not generic `upstream`

## Testing

- create scripts in `scripts/` for repeatable TUI testing workflows
- test session: use dedicated `ct-test` session with various pane states
- recursive capture: watch for claude-tmux capturing its own pane (shows "mirror effect")
- ratatui: use Clear widget at frame level for complete cleanup

## Architecture

- prefer content-based detection over process-based detection
- trait-based extensibility for tool detectors (Claude, Gemini, Aider, etc.)

## Project Context

- Fork origin: mickaelperrin/claude-tmux (remote: origin)
- Ultimate original: nielsgroen/claude-tmux (remote: nielsgroen)
- Tree view design: docs/plans/2026-01-22-session-tree-design.md
