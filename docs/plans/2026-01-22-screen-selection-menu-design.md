# Screen Selection Menu - Design Document

## Overview

Extend claude-tmux with session-level multi-pane preview, inspired by tmux `choose-tree -Zw`. When a session header is selected, show all its panes side-by-side in the preview area with labeled boxes.

## Goals

1. **Session-level view**: Select session header → see all panes at once
2. **Session actions**: Rename, kill, manage sessions from action menu
3. **Visual clarity**: Label each pane with window name (e.g., `s8`, `o1`, `ssh l2-cx`)
4. **Automatic switching**: Preview mode adapts to selection type

## Design Decisions

### 1. Selection Model

**Two-level selection architecture:**

- **Session header selected** → multi-pane preview + session action menu
- **Pane selected** → single-pane preview + pane action menu

Navigation with `j`/`k` moves between both session headers and panes. Preview automatically switches based on selection type.

**Implementation:**
```rust
enum Selection {
    Session(String),  // session name
    Pane(String),     // pane id
}
```

`App.selected` changes from `Option<String>` (pane id) to `Option<Selection>`.

### 2. Preview Switching

**Automatic based on selection:**

- Selection changes → preview immediately updates
- Session selected → `render_session_preview()`
- Pane selected → `render_pane_preview()` (existing)

No toggle key needed. Selection type determines preview content.

### 3. Pane Arrangement

**Dynamic horizontal layout with minimum width:**

```rust
const DEFAULT_MIN_PANE_WIDTH: u16 = 20;
```

Calculate how many panes fit:
```
available_width = preview_area.width - 2  // borders
pane_count_to_show = available_width / MIN_PANE_WIDTH
```

If session has more panes than fit, show first N panes + indicator:
```
┌──0:0 (s8)──┐ ┌──1:0 (s9)──┐ ┌──2:0 (o1)──┐  ... +2 more
```

**Layout:** `Layout::horizontal()` with equal chunks for visible panes.

### 4. Pane Labels

**Format:** `window:pane (window_name)`

Examples:
- `0:0 (s8)` - window 0, pane 0, SSH to server s8
- `4:0 (ssh l2-cx)` - window 4, pane 0, SSH to l2-cx

**Data source:** `#{window_name}` from tmux, which uses automatic-rename-format:
```bash
'#{?#{==:#{pane_current_command},ssh},#{s|.*@||:pane_title},#{pane_current_command}}'
```

Labels rendered as title in `Block::default().title(label).borders(Borders::ALL)`.

### 5. Pane Content Display

**Bottom-aligned with smart trimming:**

1. Capture full pane content: `tmux capture-pane -t pane_id -p`
2. Trim trailing blank lines
3. Calculate available height in preview (e.g., 28 lines)
4. Take last N lines from trimmed content
5. Render bottom-aligned in bordered box

**Rust implementation:**
```rust
fn prepare_pane_content(raw: &str, max_lines: usize) -> Vec<String> {
    let lines: Vec<String> = raw.lines().map(String::from).collect();

    // Trim trailing blanks
    let mut trimmed = lines;
    while trimmed.last().map_or(false, |l| l.trim().is_empty()) {
        trimmed.pop();
    }

    // Take last N lines
    let start = trimmed.len().saturating_sub(max_lines);
    trimmed[start..].to_vec()
}
```

### 6. Content Capture Strategy

**On-demand with caching:**

```rust
struct App {
    session_preview_cache: HashMap<String, Vec<PaneCapture>>,
    // ...
}

struct PaneCapture {
    pane_id: String,
    window_index: usize,
    window_name: String,
    content: String,
    captured_at: Instant,
}
```

**Behavior:**
- First selection of session → capture all panes, cache result
- Subsequent selections → use cached content
- Press `R` → clear cache for current session, re-capture
- Cache cleared on session list refresh

**Performance:** Capture is async/lazy. Initial selection may have 100-200ms delay for sessions with 5+ panes.

### 7. Action Menu Context

**Unified action menu with context awareness:**

Press `a` (action) key:

**When session selected:**
```
Session Actions:
  r - Rename session
  K - Kill session
  n - New window in session
  A - Attach/Detach
```

**When pane selected:**
```
Pane Actions:
  (existing pane menu)
```

**Implementation:** `App::get_action_menu_items()` checks `selected` enum variant and returns appropriate menu items.

### 8. Error Handling

**Graceful degradation per pane:**

If capture fails for a pane (pane died, timeout, permission issue):

```
┌──1:0 (s9)───────┐
│ [Error]         │
│ Pane not found  │
│                 │
└─────────────────┘
```

Show error message in that pane's box. Other panes render normally.

**Implementation:**
```rust
match capture_pane(pane_id) {
    Ok(content) => render_pane_content(content),
    Err(e) => render_error_box(format!("[Error]\n{}", e)),
}
```

### 9. Visual Layout Example

```
┌─ Session: SCX [attached] ─────────────────────────────────────────┐
│ ┌──0:0 (s8)────┐ ┌──1:0 (s9)────┐ ┌──2:0 (o1)────┐ ┌──3:0 (o2)──┐ │
│ │ root@s8:~#    │ │ root@s9:~#    │ │ root@o1:~#    │ │ root@o2:~ │ │
│ │ ls -la        │ │ htop          │ │ vim config    │ │ tail -f   │ │
│ │ ...           │ │ [CPU 45%]     │ │ ...           │ │ ...       │ │
│ └───────────────┘ └───────────────┘ └───────────────┘ └───────────┘ │
│                                                          ... +1 more  │
└───────────────────────────────────────────────────────────────────────┘
```

Each pane shows last N lines (fitting preview height), bottom-aligned, with window name in label.

## Technical Implementation

### Data Model Changes

**Current:**
```rust
pub struct App {
    pub selected: Option<String>,  // pane_id
    // ...
}
```

**New:**
```rust
pub enum Selection {
    Session(String),  // session_name
    Pane(String),     // pane_id
}

pub struct App {
    pub selected: Option<Selection>,
    pub session_preview_cache: HashMap<String, SessionPreviewData>,
    // ...
}

pub struct SessionPreviewData {
    pub panes: Vec<PaneCapture>,
    pub captured_at: Instant,
}

pub struct PaneCapture {
    pub pane_id: String,
    pub window_index: usize,
    pub pane_index: usize,
    pub window_name: String,
    pub content: String,
}
```

### Tmux Integration

**Capture session panes:**
```rust
fn capture_session_panes(session_name: &str) -> Result<Vec<PaneCapture>> {
    // 1. List panes in session
    let output = Command::new("tmux")
        .args(&[
            "list-panes",
            "-t", session_name,
            "-F", "#{pane_id}:#{window_index}:#{pane_index}:#{window_name}"
        ])
        .output()?;

    // 2. Parse pane info
    let panes: Vec<_> = parse_pane_list(&output.stdout)?;

    // 3. Capture each pane content
    panes.into_iter()
        .map(|(id, w_idx, p_idx, w_name)| {
            let content = capture_pane_content(&id)?;
            Ok(PaneCapture {
                pane_id: id,
                window_index: w_idx,
                pane_index: p_idx,
                window_name: w_name,
                content
            })
        })
        .collect()
}

fn capture_pane_content(pane_id: &str) -> Result<String> {
    let output = Command::new("tmux")
        .args(&["capture-pane", "-t", pane_id, "-p"])
        .output()?;
    Ok(String::from_utf8_lossy(&output.stdout).to_string())
}
```

### UI Rendering

**Preview dispatch:**
```rust
fn render_preview(app: &App, area: Rect, buf: &mut Buffer) {
    match &app.selected {
        Some(Selection::Session(name)) => {
            render_session_preview(app, name, area, buf)
        },
        Some(Selection::Pane(id)) => {
            render_pane_preview(app, id, area, buf)  // existing
        },
        None => {
            render_empty_preview(area, buf)
        }
    }
}
```

**Multi-pane layout:**
```rust
fn render_session_preview(app: &App, session_name: &str, area: Rect, buf: &mut Buffer) {
    // Get or capture panes
    let panes = app.get_or_capture_session_panes(session_name);

    // Calculate how many fit
    let min_width = 20;  // TODO: make configurable
    let pane_count = ((area.width - 2) / min_width).min(panes.len());

    // Create horizontal layout
    let chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints(vec![Constraint::Ratio(1, pane_count); pane_count])
        .split(area);

    // Render each pane
    for (i, pane) in panes.iter().take(pane_count).enumerate() {
        render_pane_box(pane, chunks[i], buf);
    }

    // Show "... +N more" if truncated
    if panes.len() > pane_count {
        let remaining = panes.len() - pane_count;
        render_more_indicator(remaining, area, buf);
    }
}

fn render_pane_box(pane: &PaneCapture, area: Rect, buf: &mut Buffer) {
    // Label: "window:pane (name)"
    let label = format!("{}:{} ({})",
        pane.window_index, pane.pane_index, pane.window_name);

    // Prepare content (trim + take last N lines)
    let max_lines = area.height.saturating_sub(2) as usize;  // minus borders
    let lines = prepare_pane_content(&pane.content, max_lines);

    // Render bordered box
    let block = Block::default()
        .title(label)
        .borders(Borders::ALL);
    let inner = block.inner(area);
    block.render(area, buf);

    // Render content bottom-aligned
    let start_y = inner.bottom().saturating_sub(lines.len() as u16);
    for (i, line) in lines.iter().enumerate() {
        buf.set_string(inner.x, start_y + i as u16, line, Style::default());
    }
}
```

### Navigation Logic

**Selection movement:**
```rust
fn move_selection_down(app: &mut App) {
    let visible = app.get_visible_items();  // mix of sessions and panes

    match &app.selected {
        Some(Selection::Session(name)) => {
            // Find next item (might be pane or session)
            let next = find_next_after_session(visible, name);
            app.selected = next;
        },
        Some(Selection::Pane(id)) => {
            let next = find_next_after_pane(visible, id);
            app.selected = next;
        },
        None => {
            app.selected = visible.first().cloned();
        }
    }
}
```

**Tree items structure:**
```rust
enum TreeItem {
    Session { name: String, attached: bool },
    Pane { id: String, session: String, /* ... */ },
}
```

Navigation builds flat list of `TreeItem`s respecting filter state, then moves up/down through that list.

### Action Menu Integration

**Menu item generation:**
```rust
impl App {
    fn get_action_menu_items(&self) -> Vec<ActionMenuItem> {
        match &self.selected {
            Some(Selection::Session(name)) => vec![
                ActionMenuItem::new("r", "Rename session"),
                ActionMenuItem::new("K", "Kill session"),
                ActionMenuItem::new("n", "New window"),
                ActionMenuItem::new("A", "Attach/Detach"),
            ],
            Some(Selection::Pane(_)) => {
                self.get_pane_action_menu()  // existing
            },
            None => vec![],
        }
    }
}
```

**Action handlers:**
```rust
fn handle_action(app: &mut App, key: char) {
    match &app.selected {
        Some(Selection::Session(name)) => {
            match key {
                'r' => app.mode = Mode::RenameSession(name.clone()),
                'K' => app.mode = Mode::ConfirmKillSession(name.clone()),
                'n' => create_window_in_session(name),
                'A' => toggle_attach_detach(name),
                _ => {}
            }
        },
        Some(Selection::Pane(id)) => {
            handle_pane_action(app, id, key)  // existing
        },
        None => {}
    }
}
```

## Testing Strategy

### Test Session Setup

Use existing `ct-test` session + create multi-pane session:

```bash
# Create test session with multiple windows
tmux new-session -d -s ct-multi
tmux rename-window -t ct-multi:0 "s8"
tmux new-window -t ct-multi -n "s9"
tmux new-window -t ct-multi -n "o1"
tmux new-window -t ct-multi -n "ssh-l2"

# Add content to each pane
tmux send-keys -t ct-multi:0 "echo 'Server s8'" Enter
tmux send-keys -t ct-multi:1 "htop" Enter
tmux send-keys -t ct-multi:2 "vim" Enter
tmux send-keys -t ct-multi:3 "ssh l2-cx" Enter
```

### Test Cases

1. **Selection navigation**
   - Navigate with `j`/`k` through sessions and panes
   - Verify selection highlights correct item
   - Verify preview switches automatically

2. **Multi-pane preview**
   - Select session header
   - Verify all panes appear side-by-side
   - Verify labels show correct window names
   - Verify content is bottom-aligned, no trailing blanks

3. **Dynamic width**
   - Resize terminal
   - Verify pane count adjusts
   - Verify "... +N more" appears when truncated

4. **Content capture**
   - First selection: measure capture time
   - Subsequent selections: verify cached (instant)
   - Press `R`: verify re-capture

5. **Action menu**
   - Select session: verify session actions appear
   - Select pane: verify pane actions appear
   - Execute rename: verify dialog opens with correct session

6. **Error handling**
   - Kill a pane while session preview is cached
   - Refresh: verify error message in that pane's box
   - Other panes still render

7. **Edge cases**
   - Session with 1 pane
   - Session with 10+ panes
   - Empty panes (no content)
   - Panes with ANSI colors
   - Very wide terminal (100+ columns)
   - Very narrow terminal (40 columns)

### Verification Commands

```bash
# Rebuild and reload
cargo build --release
./scripts/reload-test.sh

# Capture UI state
tmux capture-pane -t ct-test -p > /tmp/ui-state.txt
cat /tmp/ui-state.txt | tail -30

# Check session structure
tmux list-panes -t ct-multi -F "#{window_index}:#{pane_index} #{window_name}"
```

## Implementation Phases

### Phase 1: Data Model (Foundation)
- [ ] Change `App.selected` to `Selection` enum
- [ ] Add `SessionPreviewData` and `PaneCapture` structs
- [ ] Add `session_preview_cache` to `App`
- [ ] Update all selection references in codebase

### Phase 2: Tmux Integration
- [ ] Implement `capture_session_panes(session_name)`
- [ ] Implement `capture_pane_content(pane_id)`
- [ ] Add `prepare_pane_content(raw, max_lines)` with trim logic
- [ ] Test capture with ct-multi session

### Phase 3: UI Rendering
- [ ] Implement `render_session_preview()`
- [ ] Implement `render_pane_box()` with labels
- [ ] Add bottom-aligned content rendering
- [ ] Add "... +N more" indicator
- [ ] Test with various terminal widths

### Phase 4: Navigation
- [ ] Build `TreeItem` enum for mixed session/pane list
- [ ] Update `move_selection_up/down()` to handle both types
- [ ] Update tree rendering to support session header selection
- [ ] Test navigation through mixed list

### Phase 5: Action Menu
- [ ] Add session action menu items
- [ ] Implement rename session dialog
- [ ] Implement kill session confirmation
- [ ] Implement new window action
- [ ] Implement attach/detach toggle
- [ ] Test context switching

### Phase 6: Caching & Refresh
- [ ] Implement cache lookup in `render_session_preview()`
- [ ] Add `R` key handler to clear cache
- [ ] Add cache invalidation on session list refresh
- [ ] Test cache behavior

### Phase 7: Polish & Edge Cases
- [ ] Error handling for failed captures
- [ ] Handle empty panes
- [ ] Handle recursive capture (current pane is claude-tmux)
- [ ] Add configurable min width (config file or const)
- [ ] Handle ANSI colors in pane content
- [ ] Test all edge cases

## Configuration

Add to config (future):

```rust
pub struct Config {
    pub min_pane_preview_width: u16,  // default: 20
    pub session_preview_cache_ttl: Duration,  // default: never expire (manual refresh)
    // ...
}
```

For now: use const `DEFAULT_MIN_PANE_WIDTH = 20`.

## Open Questions

1. **Configurable min width**: Should users be able to configure this? Or is const enough?
   - **Decision: Start with const**, add config later if requested

2. **Cache TTL**: Should cache auto-expire after N seconds?
   - **Decision: No auto-expire**, manual refresh only (simpler, more predictable)

3. **Scrolling in preview**: If content too tall for single pane box, allow scrolling within that pane?
   - **Decision: No**, show last N lines only. Pane content is for quick glance, not detailed reading. User can switch to pane for full view.

4. **Session header in tree**: Should it be a separate line or integrated with first pane?
   - **Decision: Separate line** (matches current UI structure)

## Success Criteria

- [ ] Can select session header in tree view
- [ ] Multi-pane preview appears automatically on session selection
- [ ] All panes show last N lines, no trailing blanks
- [ ] Labels show correct window names from tmux
- [ ] Action menu shows session actions when session selected
- [ ] Rename session dialog works
- [ ] Kill session confirmation works
- [ ] Cache speeds up subsequent views
- [ ] `R` key refreshes cached content
- [ ] Error handling works for missing panes
- [ ] Works on 80-column and 120-column terminals
- [ ] No performance regression (startup still <100ms)

## References

- Tmux manual: `man tmux` → `choose-tree`, `list-panes`, `capture-pane`
- Current code: `src/ui/mod.rs`, `src/app/mod.rs`, `src/tmux.rs`
- Previous design doc: `docs/plans/2026-01-22-screen-selection-menu.md`
