# claude-tmux

A terminal user interface for managing tmux sessions with AI tool detection. claude-tmux provides a tree view of all sessions and panes, with status monitoring for Claude Code and other AI tools.

## About This Fork

This is a fork combining improvements from multiple sources:

| Fork | Author | Key Contributions |
|------|--------|-------------------|
| [Original](https://github.com/nielsgroen/claude-tmux) | nielsgroen | Core concept, session management |
| [Pane-focused](https://github.com/mickaelperrin/claude-tmux) | mickaelperrin | Pane architecture, fast startup, improved UI |
| **This fork** | orgoj | Tree view, content-based detection, modular AI tool detection |

### What This Fork Adds

- **Tree View UI**: Sessions as parents, panes as children with proper tree connectors (`├─`/`└─`)
- **Content-Based Detection**: Detects AI tools by analyzing pane content, not process trees
- **Modular Detection System**: Trait-based `ToolDetector` for easy addition of new AI tools (Claude, Gemini, Aider...)
- **All Sessions Visible**: Shows all tmux sessions, not just those with Claude
- **AI Filter Toggle**: Press `f` to show only AI tool panes or all panes
- **Improved Layout**: Status symbol first, fixed-width columns, better alignment

## Installation

### Build from source

```bash
git clone https://github.com/orgoj/claude-tmux.git
cd claude-tmux
cargo build --release
```

Add this to your `~/.tmux.conf`:

```bash
bind-key C-c display-popup -E -w 60% -h 60% "/path/to/claude-tmux"
```

Reload tmux config and press `Ctrl-b, Ctrl-c` to open.

## Features

- **Session Tree View**: All tmux sessions with their panes in a tree structure
- **AI Tool Detection**: Automatic detection of Claude Code, with extensible support for other tools
- **Status Monitoring**: See if AI tools are working, idle, or waiting for input
- **Quick Switching**: Jump to any pane with Enter
- **Live Preview**: See captured content of selected pane with ANSI color support
- **Session Management**: Create, kill, rename sessions
- **Git Integration**: Branch display, worktree support, PR creation via `gh`
- **Fuzzy Filtering**: Filter panes by name or path with `/`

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

**Tree connectors:**
- `├─` for non-last panes in session
- `└─` for last pane in session

## Keybindings

### Navigation

| Key | Action |
|-----|--------|
| `j` / `↓` | Move selection down |
| `k` / `↑` | Move selection up |
| `l` / `→` / `Enter` | Expand details / switch to pane |
| `h` / `←` / `Esc` | Collapse details / back |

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

### Other

| Key | Action |
|-----|--------|
| `?` | Show help |
| `q` | Quit |

## Architecture

### Detection System

claude-tmux uses a modular, content-based detection system:

```rust
pub trait ToolDetector: Send + Sync {
    fn name(&self) -> &'static str;
    fn detect(&self, pane_content: &str) -> Option<DetectedTool>;
}
```

Detection works by:
1. Capturing pane content via `tmux capture-pane`
2. Running content through registered detectors
3. First detector to match determines the tool type and status

### Status Detection

Claude Code status is detected by analyzing pane content patterns:

| Pattern | Status |
|---------|--------|
| Input prompt with "ctrl+c to interrupt" | Working |
| Input prompt without interrupt message | Idle |
| Contains `[y/n]`, "Do you want to proceed?" | Waiting for input |
| Contains "Enter to select" (menu) | Waiting for input |

### Data Model

```rust
pub struct Session {
    pub name: String,
    pub attached: bool,
    pub windows: Vec<Window>,  // Proper hierarchy
}

pub struct Window {
    pub index: usize,
    pub name: String,
    pub panes: Vec<Pane>,
}

pub struct Pane {
    pub id: String,
    pub pane_index: usize,
    pub window_index: usize,
    pub window_name: String,
    pub current_path: PathBuf,
    pub detected_tool: Option<DetectedTool>,
    pub git_context: Option<GitContext>,
    pub content: Option<String>,  // Cached content
}
```

### Performance

- **Fast startup**: UI appears in ~50-100ms
- **Background loading**: Session list loads first, git context loads progressively
- **Batch tmux commands**: Single `list-panes -a` call for all data
- **Content caching**: Pane content cached to prevent redundant captures
- **Request deduplication**: 500ms throttling prevents duplicate refresh calls

## Project Structure

```
claude-tmux/
├── src/
│   ├── main.rs           # Entry point, terminal setup
│   ├── app/              # Application state
│   │   ├── mod.rs        # App struct, background loading
│   │   ├── mode.rs       # UI modes (Normal, ActionMenu, dialogs)
│   │   └── helpers.rs    # Path utilities
│   ├── ui/               # Rendering
│   │   ├── mod.rs        # Main render, tree view layout
│   │   ├── dialogs.rs    # Modal dialogs
│   │   └── help.rs       # Help screen
│   ├── detection/        # AI tool detection
│   │   ├── mod.rs        # ToolDetector trait, registry
│   │   └── claude.rs     # Claude Code detector
│   ├── session.rs        # Session, Pane structs
│   ├── tmux.rs           # tmux command wrapper
│   ├── git/              # Git operations
│   ├── input.rs          # Keyboard handling
│   └── scroll_state.rs   # List scrolling
└── docs/
    └── plans/            # Design documents
```

## Dependencies

- [ratatui](https://ratatui.rs/) - Terminal UI framework
- [crossterm](https://github.com/crossterm-rs/crossterm) - Terminal manipulation
- [git2](https://github.com/rust-lang/git2-rs) - Git operations
- [ansi-to-tui](https://github.com/uttarayan21/ansi-to-tui) - ANSI rendering

## License

MIT
