# claude-tmux Project

## Development

- NEVER auto-install binaries to ~/bin - create `cp-bin.sh` script instead, let user test and approve
- prefer incremental changes over big bang refactors
- keep plan files modified (uncommitted) for multi-session work
- clean up compiler warnings before considering work done
- build release version for testing
- Rust strings: NEVER use byte slicing &str[..n], always use .chars().take(n).collect() for unicode safety
- think through algorithms practically: verify with concrete examples, don't assume operations preserve counts/properties

## Git

- commits: use emoji prefixes (♻️ refactor, 📝 docs, ✨ feat, 🐛 fix, 💄 style)
- remotes: use meaningful names (e.g., author name `nielsgroen`) not generic `upstream`

## Testing

- **NEVER kill test sessions!** Use scripts to reload, not kill and recreate
- test sessions: `ct-test` (main TUI test), `ct-multi` (multi-window test)
- test scripts:
  - `scripts/reload-test.sh` - reload claude-tmux in ct-test
  - `scripts/start-test-session.sh` - start ct-test if not exists
  - `scripts/setup-multi-test.sh` - setup ct-multi if not exists
- **tmux capture-pane: ALWAYS read FULL pane without tail/head**
  - `tmux capture-pane -t ct-test -p` - read FULL pane (correct)
  - `tmux capture-pane -t ct-test -p | tail -20` - WRONG! Misses content at top
  - Content may be at top with blank space below - tail will show nothing
- TUI testing: use tmux automation (send-keys + sleep + capture-pane), not manual attach
- recursive capture: watch for claude-tmux capturing its own pane (shows "mirror effect")
- ratatui: use Clear widget at frame level for complete cleanup
- Ralph Loop: use for iterative implementation with completion promises

## Architecture

- prefer content-based detection over process-based detection
- trait-based extensibility for tool detectors (Claude, Gemini, Aider, etc.)

## Documentation

- user prefers complete documents over incremental validation - once design is clear, write full artifact
- always check existing infrastructure first: scripts/, CLAUDE.md sections, tmux config before creating new solutions

## External Skills Feedback

**superpowers:brainstorming:**
- User feedback: "Present design in sections" step can be too rigid
- Adapt presentation to user preference: if user says they understand ("chapes"), skip to writing complete document
- Note: External skill cannot be edited, documented here as project observation

## Project Context

- Fork origin: mickaelperrin/claude-tmux (remote: origin)
- Ultimate original: nielsgroen/claude-tmux (remote: nielsgroen)
- Tree view design: docs/plans/2026-01-22-session-tree-design.md
