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
   ▸ ● └─ 0:0  ~/A                  Claude (working)   (main) +2

 SCX                            [attached]
     · ├─ 0:0  ~/work/contimex                         (master) *
     · ├─ 0:1  ~/work/contimex                         (master) *
     · └─ 1:0  ~/work/contimex                         (master) *

 cc-dippy-dev                   [attached]
     ◐ └─ 0:0  ~/work/ai/...        Claude (input)     (main)
```

- `·` = non-AI pane
- `○` = AI idle, `◐` = AI waiting input, `●` = AI working
- `0:0` = window:pane index

## Keys

- `Enter` on pane → switch to pane
- `f` → toggle filter "AI tools only"
- Rest same as fork (n=new, d=delete, r=rename, ...)

## Implementation Status

### Phase 1: Detection Module - DONE (commit 5b3470f)
- [x] `detection/` - new module with ToolDetector trait, ClaudeDetector
- [x] `session.rs` - Session/Pane structs with detected_tool field
- [x] `tmux.rs` - list_sessions() returning all sessions, content-based detection

### Phase 2: Tree View UI - DONE
1. **`src/app/mod.rs`** - Data model change:
   - [x] Replace `instances: Vec<ClaudeInstance>` with `sessions: Vec<Session>`
   - [x] Add `show_ai_only: bool` for filter toggle (default: true)
   - [x] Flat pane index for selection, `visible_panes()` returns filtered list
   - [x] `selected_pane()` returns `SelectedPane<'_>`
   - [x] `toggle_ai_only_filter()` method added
   - [x] Background loading uses `list_sessions()`
   - [x] Removed legacy ClaudeInstance code

2. **`src/ui/mod.rs`** - Tree view rendering:
   - [x] Session header rows with `[attached]` indicator
   - [x] Pane rows with tree indent `└─ 0:0 ~/path ● Claude (status) branch`
   - [x] Non-AI panes: `○` symbol instead of status
   - [x] Status bar shows session/pane counts and AI filter state

3. **`src/input.rs`** - Input handling:
   - [x] `f` key toggles AI-only filter

### Preserved from fork:
- Background loading pattern
- Git context detection
- Improved UI colors
- Pane capture logic

### Phase 3: UI Polish - DONE

1. **Column alignment** - DONE
   - [x] Status symbol (●/○/◐) moved to FIRST column position
   - [x] Fixed-width path column (28 chars, truncated with `…` if needed)
   - [x] Tool name and git branch properly aligned

2. **Tree structure** - DONE
   - [x] `├─` for non-last panes, `└─` for last pane in session

3. **Current layout:**
   ```
   session-name [attached]
     ▸ ○ ├─ 0:0  ~/path/to/dir          Claude (idle)    (branch) *
       · └─ 1:0  ~/other/path                             (main)
   ```
   - `·` = non-AI pane
   - `○` = AI idle, `◐` = AI waiting input, `●` = AI working

### Future Ideas (not in scope)

- **Filter for "needs attention"** - show only AI panes that need input (Working or WaitingInput status)
