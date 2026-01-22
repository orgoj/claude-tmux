# Session Tree View Design

## Goal

Synthesize nielsgroen original (all sessions visible) with mickaelperrin fork (pane-focused, better UI) into a unified solution.

## Requirements

1. **Show all sessions** - not just Claude, but all tmux sessions
2. **Tree view** - sessions as parents, panes as children, always expanded
3. **Modular detection** - detect AI tools (Claude, Gemini, ...) from pane content, extensible
4. **Filter toggle** - `f` key to show only AI tool panes
5. **Keep fork improvements** - background loading, git context, UI colors

## Data Model

```rust
pub enum ToolType {
    Claude,
    Gemini,
}

pub struct DetectedTool {
    pub tool_type: ToolType,
    pub status: ToolStatus,  // Working, WaitingInput, Idle, Unknown
}

pub trait ToolDetector: Send + Sync {
    fn name(&self) -> &'static str;
    fn detect(&self, pane_content: &str) -> Option<DetectedTool>;
}

pub struct Pane {
    pub id: String,
    pub index: usize,
    pub current_path: PathBuf,
    pub window_index: usize,
    pub window_name: String,
    pub detected_tool: Option<DetectedTool>,
    pub git_context: Option<GitContext>,
}

pub struct Session {
    pub name: String,
    pub attached: bool,
    pub panes: Vec<Pane>,
}
```

## UI Layout

```
 cc-A                           [attached]
   └─ 0:0  ~/A                  ● Claude (Working)     main +2

 SCX                            [attached]
   ├─ 0:0  ~/work/contimex      ○ ssh
   ├─ 0:1  ~/work/contimex      ○ ssh
   └─ 1:0  ~/work/contimex      ○ ssh

 cc-dippy-dev                   [attached]
   └─ 0:0  ~/work/ai/...        ● Claude (Waiting)     main
```

- `●` = AI tool detected
- `○` = no AI tool
- `0:0` = window:pane index

## Keys

- `Enter` on pane → switch to pane
- `f` → toggle filter "AI tools only"
- Rest same as fork (n=new, d=delete, r=rename, ...)

## Implementation Changes

**From fork, modify:**
1. `tmux.rs` - add `list_sessions()` returning all sessions with panes
2. `session.rs` - add `Session` struct alongside `ClaudeInstance`
3. `detection/` - new module with trait-based detectors
4. `ui/` - tree view instead of flat list
5. Add filter toggle (`f` key)

**Keep from fork:**
- Background loading
- Git context detection
- Improved UI colors
- Pane capture logic
