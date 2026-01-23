# tmuxclai

> ⚠️ **ARCHIVED PROJECT**

**This project is archived.** Development has moved to a fork of [tmuxcc](https://github.com/kkharji/tmuxcc), which already implements many of the features envisioned for tmuxclai.

---

## Original Vision

**tmuxclai** was intended to be a highly configurable terminal user interface for managing multiple AI agents (Claude Code, Gemini, Pi, and more) across tmux sessions. Born from the need to control diverse AI workflows from a single, powerful interface.

## Vision

tmuxclai aims to be the **central command center** for all your AI-powered development workflows:

- 🤖 **Multi-AI Support**: Claude, Gemini, Pi, and any AI agent
- 🎛️ **Highly Configurable**: Multi-level configuration (global/project/agent-type/session)
- 🚀 **Standalone or Embedded**: Run as dedicated panel or tmux popup
- 🔗 **Integrated AI Processing**: Built-in AI pipelines for screen capture → analysis → action
- ⚡ **Batch Operations**: Control multiple sessions simultaneously
- 🎨 **Context-Aware Menus**: Dynamic menus based on session state and agent type

**See [IDEAS.md](IDEAS.md) for the complete vision and roadmap.**

## Current Features

While we work toward the full vision, tmuxclai already provides:

### Session Management
- **Tree View UI**: Sessions as parents, panes as children with tree connectors (`├─`/`└─`)
- **All Sessions Visible**: Shows all tmux sessions, not just AI tools
- **Quick Switching**: Jump to any pane with Enter
- **Session Operations**: Create, kill, rename sessions

### AI Tool Detection
- **Content-Based Detection**: Analyzes pane content, not process trees
- **Modular System**: Trait-based `ToolDetector` for extensibility
- **Status Monitoring**: Working/Idle/Waiting states
- **AI Filter Toggle**: Press `f` to show only AI tool panes

### UI & Performance
- **Live Preview**: See captured content with ANSI color support
- **Fast Startup**: UI appears in ~50-100ms
- **Smart Caching**: Prevents redundant tmux calls
- **Git Integration**: Branch display, worktree support

## Installation

### Build from source

```bash
git clone https://github.com/orgoj/tmuxclai.git
cd tmuxclai
cargo build --release
```

### Setup tmux binding

Add to your `~/.tmux.conf`:

```bash
bind-key C-c display-popup -E -w 60% -h 60% "/path/to/tmuxclai"
```

Reload tmux config and press `Ctrl-b, Ctrl-c` to open.

## Usage

### Navigation

| Key | Action |
|-----|--------|
| `j` / `↓` | Move selection down |
| `k` / `↑` | Move selection up |
| `Enter` | Switch to selected pane |
| `Esc` | Back/collapse |

### Filtering

| Key | Action |
|-----|--------|
| `f` | Toggle AI-only filter |
| `/` | Filter by name/path |
| `Ctrl+c` | Clear filter |

### Actions

| Key | Action |
|-----|--------|
| `n` | Create new session |
| `K` | Kill selected session |
| `r` | Rename selected session |
| `R` | Refresh session list |
| `?` | Show help |
| `q` | Quit |

## UI Layout

```
session-name [attached]
  ▸ ○ ├─ 0:0  ~/path/to/project      Claude (idle)    (branch) *
    · └─ 1:0  ~/other/path                             (main)
```

**Status symbols:**
| Symbol | Meaning |
|--------|---------|
| `·` | Non-AI pane |
| `○` | AI tool idle |
| `◐` | AI tool waiting for input |
| `●` | AI tool working |

## Architecture

### Detection System

Modular, content-based AI tool detection:

```rust
pub trait ToolDetector: Send + Sync {
    fn name(&self) -> &'static str;
    fn detect(&self, pane_content: &str) -> Option<DetectedTool>;
}
```

Detection workflow:
1. Capture pane content via `tmux capture-pane`
2. Run content through registered detectors
3. First detector to match determines tool type and status

### Project Structure

```
tmuxclai/
├── src/
│   ├── main.rs           # Entry point
│   ├── app/              # Application state
│   ├── ui/               # Rendering
│   ├── detection/        # AI tool detection
│   │   ├── mod.rs        # ToolDetector trait
│   │   └── claude.rs     # Claude Code detector
│   ├── session.rs        # Data structures
│   ├── tmux.rs           # tmux commands
│   ├── git/              # Git operations
│   └── input.rs          # Keyboard handling
├── scripts/              # Development scripts
├── docs/                 # Documentation
└── IDEAS.md              # Vision & roadmap
```

## Development

### Testing

```bash
# Build release version
cargo build --release

# Start test session
./scripts/start-test-session.sh

# Reload after changes
./scripts/reload-test.sh
```

### Philosophy

- **Wild development**: No backward compatibility, fast iteration
- **Clean slate**: No legacy constraints from original project
- **Research-first**: Always check current best practices before implementing
- **User-centric**: Build for real workflows, not theoretical use cases

See [CLAUDE.md](CLAUDE.md) for complete development guidelines.

## Contributing

**This project is archived.** No further development is planned here.

For contributions to the successor project, see [tmuxcc](https://github.com/kkharji/tmuxcc).

## Original Roadmap

The following features were planned but development has moved to tmuxcc:

- [ ] Multi-AI detector support (Gemini, Pi, Aider)
- [ ] Configurable command pipelines
- [ ] Multi-level configuration system
- [ ] Context-aware dynamic menus
- [ ] Batch session operations
- [ ] Integrated AI processing workflows
- [ ] Standalone panel mode

See [IDEAS.md](IDEAS.md) for the complete original vision.

## Dependencies

- [ratatui](https://ratatui.rs/) 0.29 - Terminal UI framework
- [crossterm](https://github.com/crossterm-rs/crossterm) - Terminal manipulation
- [git2](https://github.com/rust-lang/git2-rs) - Git operations
- [ansi-to-tui](https://github.com/uttarayan21/ansi-to-tui) - ANSI rendering

## License

AGPL-3.0-only

---

## Origins & Why Archived

**tmuxclai** was born from [claude-tmux](https://github.com/nielsgroen/claude-tmux) by Niels Groeneveld, which provided the initial concept of a TUI for managing Claude Code sessions. The [mickaelperrin fork](https://github.com/mickaelperrin/claude-tmux) contributed improved pane architecture and fast startup optimizations.

During the rename and planning phase, we discovered [tmuxcc](https://github.com/kkharji/tmuxcc), which already implements many of the features we had envisioned:
- Multi-AI support and extensibility
- Advanced tmux integration
- Configurable architecture
- Active development

Rather than reinventing the wheel, development has moved to a fork of tmuxcc. This repository is preserved for reference and learning purposes.

**If you're looking for a powerful tmux AI control center, check out [tmuxcc](https://github.com/kkharji/tmuxcc).**
