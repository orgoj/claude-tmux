# Screen Selection Menu - Implementation Plan

## Ralph Loop Prompt

This plan is designed for iterative implementation using Ralph Loop methodology.

## Success Criteria (Completion Promise)

Output `<promise>SCREEN_SELECTION_COMPLETE</promise>` when ALL of the following are verified:

1. ✅ Data model changed to `Selection` enum
2. ✅ Session-level multi-pane preview renders correctly
3. ✅ Navigation works between sessions and panes
4. ✅ Action menu shows correct items for session vs pane
5. ✅ Rename session dialog works
6. ✅ Kill session confirmation works
7. ✅ Cache mechanism works (fast subsequent views)
8. ✅ `R` key refreshes cached content
9. ✅ All existing functionality still works (no regressions)
10. ✅ Manual testing with ct-multi session passes all test cases
11. ✅ Code compiles with `cargo build --release` without warnings

## Implementation Steps

### Step 1: Data Model Changes

**Goal:** Change `App.selected` to support both session and pane selection.

**Files to modify:**
- `src/app/mod.rs`
- `src/session.rs` (if needed)

**Tasks:**
1. Define `Selection` enum:
   ```rust
   pub enum Selection {
       Session(String),  // session name
       Pane(String),     // pane id
   }
   ```

2. Change `App.selected`:
   ```rust
   // OLD: pub selected: Option<String>
   // NEW:
   pub selected: Option<Selection>
   ```

3. Add cache structures:
   ```rust
   pub struct SessionPreviewData {
       pub panes: Vec<PaneCapture>,
       pub captured_at: std::time::Instant,
   }

   pub struct PaneCapture {
       pub pane_id: String,
       pub window_index: usize,
       pub pane_index: usize,
       pub window_name: String,
       pub content: String,
   }

   // Add to App:
   pub session_preview_cache: std::collections::HashMap<String, SessionPreviewData>
   ```

4. Update ALL code that references `app.selected` to handle the enum:
   - Pattern match on `Selection::Session` vs `Selection::Pane`
   - Fix compilation errors systematically
   - Common locations: navigation, rendering, action handlers

**Verification:**
```bash
cargo build --release
# Should compile with no errors
```

**DO NOT PROCEED to Step 2 until Step 1 compiles successfully.**

---

### Step 2: Tmux Capture Functions

**Goal:** Add functions to capture session panes and their content.

**Files to modify:**
- `src/tmux.rs`

**Tasks:**
1. Add `capture_session_panes()` function:
   ```rust
   pub fn capture_session_panes(session_name: &str) -> Result<Vec<PaneCapture>, Box<dyn std::error::Error>> {
       // 1. List panes in session
       let output = std::process::Command::new("tmux")
           .args(&[
               "list-panes",
               "-t", session_name,
               "-F", "#{pane_id}:#{window_index}:#{pane_index}:#{window_name}"
           ])
           .output()?;

       // 2. Parse output
       let list = String::from_utf8_lossy(&output.stdout);
       let mut panes = Vec::new();

       for line in list.lines() {
           let parts: Vec<&str> = line.split(':').collect();
           if parts.len() >= 4 {
               let pane_id = parts[0].to_string();
               let window_index = parts[1].parse().unwrap_or(0);
               let pane_index = parts[2].parse().unwrap_or(0);
               let window_name = parts[3].to_string();

               // Capture content for this pane
               let content = capture_pane_content(&pane_id)?;

               panes.push(PaneCapture {
                   pane_id,
                   window_index,
                   pane_index,
                   window_name,
                   content,
               });
           }
       }

       Ok(panes)
   }
   ```

2. Add `capture_pane_content()` helper:
   ```rust
   fn capture_pane_content(pane_id: &str) -> Result<String, Box<dyn std::error::Error>> {
       let output = std::process::Command::new("tmux")
           .args(&["capture-pane", "-t", pane_id, "-p"])
           .output()?;
       Ok(String::from_utf8_lossy(&output.stdout).to_string())
   }
   ```

3. Add `prepare_pane_content()` for trimming:
   ```rust
   pub fn prepare_pane_content(raw: &str, max_lines: usize) -> Vec<String> {
       let lines: Vec<String> = raw.lines().map(String::from).collect();

       // Trim trailing blank lines
       let mut trimmed = lines;
       while trimmed.last().map_or(false, |l| l.trim().is_empty()) {
           trimmed.pop();
       }

       // Take last N lines
       let start = trimmed.len().saturating_sub(max_lines);
       trimmed[start..].to_vec()
   }
   ```

**Verification:**
```bash
cargo build --release
# Test capture manually
tmux new-session -d -s test-capture
cargo run -- # or test in dev
```

**DO NOT PROCEED to Step 3 until capture functions work correctly.**

---

### Step 3: Multi-Pane Preview Rendering

**Goal:** Implement session-level multi-pane preview in UI.

**Files to modify:**
- `src/ui/mod.rs`

**Tasks:**
1. Update `render_preview()` to dispatch based on selection:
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

2. Implement `render_session_preview()`:
   ```rust
   fn render_session_preview(app: &App, session_name: &str, area: Rect, buf: &mut Buffer) {
       use ratatui::layout::{Layout, Direction, Constraint};
       use ratatui::widgets::{Block, Borders, Paragraph};

       // Get or capture panes
       let panes = match app.session_preview_cache.get(session_name) {
           Some(data) => &data.panes,
           None => {
               // Need to capture - this should be done in App logic
               // For now, show loading message
               let block = Block::default()
                   .title("Loading...")
                   .borders(Borders::ALL);
               block.render(area, buf);
               return;
           }
       };

       // Calculate layout
       const MIN_WIDTH: u16 = 20;
       let available_width = area.width.saturating_sub(2);
       let pane_count = (available_width / MIN_WIDTH).min(panes.len() as u16) as usize;

       if pane_count == 0 {
           return;
       }

       // Create horizontal chunks
       let constraints = vec![Constraint::Ratio(1, pane_count as u32); pane_count];
       let chunks = Layout::default()
           .direction(Direction::Horizontal)
           .constraints(constraints)
           .split(area);

       // Render each pane
       for (i, pane) in panes.iter().take(pane_count).enumerate() {
           render_pane_box(pane, chunks[i], buf, area.height);
       }

       // Show "... +N more" if truncated
       if panes.len() > pane_count {
           let remaining = panes.len() - pane_count;
           let msg = format!("... +{} more", remaining);
           buf.set_string(
               area.right().saturating_sub(msg.len() as u16 + 2),
               area.bottom().saturating_sub(1),
               msg,
               Style::default().fg(Color::DarkGray)
           );
       }
   }
   ```

3. Implement `render_pane_box()`:
   ```rust
   fn render_pane_box(pane: &PaneCapture, area: Rect, buf: &mut Buffer, preview_height: u16) {
       use ratatui::widgets::{Block, Borders, Paragraph};

       // Label: "window:pane (name)"
       let label = format!("{}:{} ({})",
           pane.window_index, pane.pane_index, pane.window_name);

       // Create bordered box
       let block = Block::default()
           .title(label)
           .borders(Borders::ALL);
       let inner = block.inner(area);
       block.render(area, buf);

       // Prepare content (trim + take last N lines)
       let max_lines = inner.height as usize;
       let lines = crate::tmux::prepare_pane_content(&pane.content, max_lines);

       // Render content bottom-aligned
       let start_y = inner.bottom().saturating_sub(lines.len() as u16);
       for (i, line) in lines.iter().enumerate() {
           let y = start_y + i as u16;
           if y < inner.bottom() {
               // Truncate line if too wide
               let max_width = inner.width as usize;
               let display_line = if line.len() > max_width {
                   &line[..max_width]
               } else {
                   line
               };
               buf.set_string(inner.x, y, display_line, Style::default());
           }
       }
   }
   ```

**Verification:**
```bash
cargo build --release
# Run and visually inspect multi-pane preview
./target/release/claude-tmux
# Select a session header, should see multi-pane view
```

**DO NOT PROCEED to Step 4 until multi-pane preview renders correctly.**

---

### Step 4: Cache Mechanism

**Goal:** Implement on-demand capture with caching in App.

**Files to modify:**
- `src/app/mod.rs`

**Tasks:**
1. Add method to get or capture session panes:
   ```rust
   impl App {
       pub fn get_or_capture_session_panes(&mut self, session_name: &str) -> &Vec<PaneCapture> {
           use std::time::Instant;

           // Check cache
           if !self.session_preview_cache.contains_key(session_name) {
               // Capture panes
               match crate::tmux::capture_session_panes(session_name) {
                   Ok(panes) => {
                       self.session_preview_cache.insert(
                           session_name.to_string(),
                           SessionPreviewData {
                               panes,
                               captured_at: Instant::now(),
                           }
                       );
                   },
                   Err(e) => {
                       // Create empty cache entry with error
                       eprintln!("Failed to capture session {}: {}", session_name, e);
                       self.session_preview_cache.insert(
                           session_name.to_string(),
                           SessionPreviewData {
                               panes: vec![],
                               captured_at: Instant::now(),
                           }
                       );
                   }
               }
           }

           &self.session_preview_cache.get(session_name).unwrap().panes
       }

       pub fn clear_session_cache(&mut self, session_name: &str) {
           self.session_preview_cache.remove(session_name);
       }

       pub fn clear_all_session_caches(&mut self) {
           self.session_preview_cache.clear();
       }
   }
   ```

2. Update `render_session_preview()` to call `get_or_capture_session_panes()`:
   ```rust
   // In render_session_preview():
   // OLD: let panes = match app.session_preview_cache.get(session_name) { ... }
   // NEW:
   let panes = app.get_or_capture_session_panes(session_name);
   ```

   **NOTE:** This requires `&mut App` instead of `&App` in render. You may need to adjust signature or use RefCell/interior mutability pattern.

3. Add `R` key handler to refresh cache:
   ```rust
   // In input.rs or wherever key handling is:
   KeyCode::Char('R') => {
       match &app.selected {
           Some(Selection::Session(name)) => {
               app.clear_session_cache(name);
               // Cache will be re-populated on next render
           },
           _ => {
               // Global refresh (existing behavior)
               app.reload_sessions();
           }
       }
   }
   ```

**Verification:**
```bash
cargo build --release
# Test:
# 1. Select session - first time slow (capture)
# 2. Navigate away and back - fast (cached)
# 3. Press R - slow again (re-capture)
```

**DO NOT PROCEED to Step 5 until caching works correctly.**

---

### Step 5: Navigation Updates

**Goal:** Update navigation to support selecting session headers.

**Files to modify:**
- `src/app/mod.rs`
- `src/ui/mod.rs` (tree rendering)

**Tasks:**
1. Create `TreeItem` enum for mixed list:
   ```rust
   #[derive(Clone, Debug)]
   pub enum TreeItem {
       Session {
           name: String,
           attached: bool
       },
       Pane {
           id: String,
           session_name: String,
           window_index: usize,
           pane_index: usize,
           current_path: PathBuf,
           detected_tool: Option<DetectedTool>,
           git_context: Option<GitContext>,
       },
   }
   ```

2. Add method to build visible items list:
   ```rust
   impl App {
       fn get_visible_tree_items(&self) -> Vec<TreeItem> {
           let mut items = Vec::new();

           for session in &self.sessions {
               // Add session header
               items.push(TreeItem::Session {
                   name: session.name.clone(),
                   attached: session.attached,
               });

               // Add panes (filtered if needed)
               let visible_panes = self.visible_panes_for_session(&session.name);
               for pane in visible_panes {
                   items.push(TreeItem::Pane {
                       id: pane.id.clone(),
                       session_name: session.name.clone(),
                       window_index: pane.window_index,
                       pane_index: pane.pane_index,
                       current_path: pane.current_path.clone(),
                       detected_tool: pane.detected_tool.clone(),
                       git_context: pane.git_context.clone(),
                   });
               }
           }

           items
       }
   }
   ```

3. Update `move_selection_down/up()`:
   ```rust
   pub fn move_selection_down(&mut self) {
       let items = self.get_visible_tree_items();
       if items.is_empty() {
           return;
       }

       let current_idx = match &self.selected {
           Some(Selection::Session(name)) => {
               items.iter().position(|item| {
                   matches!(item, TreeItem::Session { name: n, .. } if n == name)
               })
           },
           Some(Selection::Pane(id)) => {
               items.iter().position(|item| {
                   matches!(item, TreeItem::Pane { id: i, .. } if i == id)
               })
           },
           None => None,
       };

       let next_idx = match current_idx {
           Some(idx) if idx + 1 < items.len() => idx + 1,
           None => 0,
           _ => return, // Already at end
       };

       self.selected = Some(match &items[next_idx] {
           TreeItem::Session { name, .. } => Selection::Session(name.clone()),
           TreeItem::Pane { id, .. } => Selection::Pane(id.clone()),
       });

       self.scroll_state.select(next_idx);
   }

   // Similar for move_selection_up()
   ```

4. Update tree rendering to highlight session headers:
   ```rust
   // In render_tree() or similar:
   // Determine if current line is selected
   let is_selected = match (&app.selected, &tree_item) {
       (Some(Selection::Session(sel_name)), TreeItem::Session { name, .. }) =>
           sel_name == name,
       (Some(Selection::Pane(sel_id)), TreeItem::Pane { id, .. }) =>
           sel_id == id,
       _ => false,
   };

   let style = if is_selected {
       Style::default().bg(Color::DarkGray).fg(Color::White)
   } else {
       Style::default()
   };
   ```

**Verification:**
```bash
cargo build --release
# Test navigation:
# - j/k should move through both sessions and panes
# - Selection highlight should work for both
# - Preview should switch automatically
```

**DO NOT PROCEED to Step 6 until navigation works correctly.**

---

### Step 6: Action Menu Context

**Goal:** Make action menu context-aware (session vs pane actions).

**Files to modify:**
- `src/app/mod.rs` (or wherever action menu is defined)
- `src/app/mode.rs` (if using mode system)

**Tasks:**
1. Update `get_action_menu_items()`:
   ```rust
   impl App {
       pub fn get_action_menu_items(&self) -> Vec<(&str, &str)> {
           match &self.selected {
               Some(Selection::Session(_)) => vec![
                   ("r", "Rename session"),
                   ("K", "Kill session"),
                   ("n", "New window"),
                   ("A", "Attach/Detach"),
               ],
               Some(Selection::Pane(_)) => {
                   // Existing pane menu
                   vec![
                       ("K", "Kill pane"),
                       // ... other pane actions
                   ]
               },
               None => vec![],
           }
       }
   }
   ```

2. Implement session action handlers:
   ```rust
   pub fn handle_action_menu_input(&mut self, key: char) {
       match &self.selected {
           Some(Selection::Session(name)) => {
               match key {
                   'r' => {
                       self.mode = Mode::RenameSession(name.clone());
                   },
                   'K' => {
                       self.mode = Mode::ConfirmKillSession(name.clone());
                   },
                   'n' => {
                       self.create_window_in_session(name);
                   },
                   'A' => {
                       self.toggle_attach_detach(name);
                   },
                   _ => {}
               }
           },
           Some(Selection::Pane(id)) => {
               // Existing pane action handling
               self.handle_pane_action(id, key);
           },
           None => {}
       }
   }
   ```

3. Add new Mode variants (if using mode system):
   ```rust
   pub enum Mode {
       Normal,
       ActionMenu,
       RenameSession(String),       // NEW
       ConfirmKillSession(String),  // NEW
       // ... existing modes
   }
   ```

4. Implement session action functions:
   ```rust
   impl App {
       fn create_window_in_session(&mut self, session_name: &str) {
           use std::process::Command;
           let _ = Command::new("tmux")
               .args(&["new-window", "-t", session_name])
               .output();
           self.reload_sessions();
       }

       fn toggle_attach_detach(&mut self, session_name: &str) {
           use std::process::Command;
           // Check if attached
           let session = self.sessions.iter()
               .find(|s| s.name == session_name);

           if let Some(session) = session {
               if session.attached {
                   let _ = Command::new("tmux")
                       .args(&["detach-client", "-s", session_name])
                       .output();
               } else {
                   let _ = Command::new("tmux")
                       .args(&["attach-session", "-t", session_name])
                       .output();
               }
               self.reload_sessions();
           }
       }
   }
   ```

5. Implement rename session dialog:
   ```rust
   // In dialogs.rs or similar:
   pub fn render_rename_session_dialog(session_name: &str, input: &str, area: Rect, buf: &mut Buffer) {
       let block = Block::default()
           .title(format!("Rename Session: {}", session_name))
           .borders(Borders::ALL);
       let inner = block.inner(area);
       block.render(area, buf);

       let paragraph = Paragraph::new(input);
       paragraph.render(inner, buf);
   }

   // Handle input in main input handler:
   Mode::RenameSession(old_name) => {
       match key.code {
           KeyCode::Enter => {
               // Execute rename
               let new_name = app.input_buffer.clone();
               let _ = Command::new("tmux")
                   .args(&["rename-session", "-t", &old_name, &new_name])
                   .output();
               app.reload_sessions();
               app.mode = Mode::Normal;
               app.input_buffer.clear();
           },
           KeyCode::Esc => {
               app.mode = Mode::Normal;
               app.input_buffer.clear();
           },
           KeyCode::Char(c) => {
               app.input_buffer.push(c);
           },
           KeyCode::Backspace => {
               app.input_buffer.pop();
           },
           _ => {}
       }
   }
   ```

6. Implement kill session confirmation:
   ```rust
   // Similar to rename, but with confirmation dialog
   Mode::ConfirmKillSession(session_name) => {
       match key.code {
           KeyCode::Char('y') | KeyCode::Char('Y') => {
               let _ = Command::new("tmux")
                   .args(&["kill-session", "-t", &session_name])
                   .output();
               app.reload_sessions();
               app.mode = Mode::Normal;
           },
           KeyCode::Char('n') | KeyCode::Char('N') | KeyCode::Esc => {
               app.mode = Mode::Normal;
           },
           _ => {}
       }
   }
   ```

**Verification:**
```bash
cargo build --release
# Test each action:
# 1. Select session, press 'a', verify session menu appears
# 2. Press 'r', verify rename dialog opens
# 3. Type new name, press Enter, verify session renamed
# 4. Select session, press 'a', press 'K', verify kill confirmation
# 5. Press 'y', verify session killed
# 6. Select pane, press 'a', verify pane menu appears
```

**DO NOT PROCEED to Step 7 until all action menu items work correctly.**

---

### Step 7: Testing & Polish

**Goal:** Comprehensive testing, edge cases, and final polish.

**Tasks:**
1. Create test session script:
   ```bash
   #!/bin/bash
   # scripts/create-test-multi-session.sh

   SESSION="ct-multi"

   # Kill if exists
   tmux kill-session -t "$SESSION" 2>/dev/null

   # Create session with multiple windows
   tmux new-session -d -s "$SESSION"
   tmux rename-window -t "$SESSION:0" "s8"
   tmux send-keys -t "$SESSION:0" "echo 'Server s8'" Enter
   tmux send-keys -t "$SESSION:0" "echo 'Line 2'" Enter
   tmux send-keys -t "$SESSION:0" "echo 'Line 3'" Enter

   tmux new-window -t "$SESSION" -n "s9"
   tmux send-keys -t "$SESSION:1" "htop" Enter

   tmux new-window -t "$SESSION" -n "o1"
   tmux send-keys -t "$SESSION:2" "vim" Enter

   tmux new-window -t "$SESSION" -n "o2"
   tmux send-keys -t "$SESSION:3" "tail -f /var/log/syslog" Enter

   tmux new-window -t "$SESSION" -n "ssh-l2"
   tmux send-keys -t "$SESSION:4" "echo 'SSH to l2-cx'" Enter

   echo "Test session '$SESSION' created with 5 windows"
   ```

   Make executable: `chmod +x scripts/create-test-multi-session.sh`

2. Run comprehensive tests:
   ```bash
   # Create test session
   ./scripts/create-test-multi-session.sh

   # Build and run
   cargo build --release
   ./target/release/claude-tmux

   # Test cases:
   # [ ] Navigate to ct-multi session header with j/k
   # [ ] Verify multi-pane preview shows all 5 panes
   # [ ] Verify labels show correct window names (s8, s9, o1, o2, ssh-l2)
   # [ ] Verify content is bottom-aligned
   # [ ] Verify no trailing blank lines
   # [ ] Navigate away and back - verify cached (instant)
   # [ ] Press R - verify re-capture
   # [ ] Resize terminal - verify pane count adjusts
   # [ ] Select session, press 'a', verify session menu
   # [ ] Rename session - verify works
   # [ ] Kill session - verify confirmation and execution
   # [ ] Select pane, press 'a', verify pane menu
   # [ ] Navigate with j/k through sessions and panes
   # [ ] Verify preview switches automatically
   # [ ] Test with 1-pane session
   # [ ] Test with 10+ pane session (create new test session)
   # [ ] Test error handling (kill pane while cached, then refresh)
   ```

3. Handle edge cases:
   - **Empty session**: No panes (shouldn't happen, but handle gracefully)
   - **Single pane**: Should work, just one box
   - **Many panes**: Show first N + "... +X more"
   - **Pane dies during cache**: Show error on refresh
   - **Recursive capture**: If selected pane is claude-tmux itself, show message
   - **ANSI colors**: Handle or strip (test with htop, vim)
   - **Very wide/narrow terminal**: Test at 40 and 200 columns

4. Error handling improvements:
   ```rust
   // In render_pane_box, wrap content rendering in Result:
   fn render_pane_box_safe(pane: &PaneCapture, area: Rect, buf: &mut Buffer, height: u16) {
       match render_pane_box_inner(pane, area, buf, height) {
           Ok(_) => {},
           Err(e) => {
               // Render error message
               let block = Block::default()
                   .title(format!("{}:{} (error)", pane.window_index, pane.pane_index))
                   .borders(Borders::ALL);
               let inner = block.inner(area);
               block.render(area, buf);

               let error_msg = format!("[Error]\n{}", e);
               let paragraph = Paragraph::new(error_msg)
                   .style(Style::default().fg(Color::Red));
               paragraph.render(inner, buf);
           }
       }
   }
   ```

5. Performance check:
   ```bash
   # Startup time should still be <100ms
   time ./target/release/claude-tmux --help

   # First session selection: 100-200ms acceptable
   # Subsequent selections: <10ms (cached)
   ```

6. Code cleanup:
   - Remove debug prints
   - Add comments for complex logic
   - Ensure consistent code style
   - Fix any compiler warnings:
     ```bash
     cargo build --release 2>&1 | grep warning
     # Should be 0 warnings
     ```

7. Documentation updates:
   - Update README.md with new keybindings
   - Update architecture section with Selection enum
   - Add screenshots/examples if possible

**Final Verification Checklist:**

Run through EVERY item:

```
[ ] cargo build --release - NO WARNINGS
[ ] Navigation: j/k moves through sessions and panes
[ ] Preview: automatically switches single/multi-pane
[ ] Multi-pane: shows all panes side-by-side with labels
[ ] Labels: show correct window names
[ ] Content: bottom-aligned, no trailing blanks
[ ] Cache: subsequent views are instant
[ ] Refresh: R key re-captures content
[ ] Action menu: shows session actions when session selected
[ ] Action menu: shows pane actions when pane selected
[ ] Rename session: works correctly
[ ] Kill session: confirmation and execution work
[ ] New window: creates window in correct session
[ ] Attach/detach: toggles correctly
[ ] Edge case: 1-pane session works
[ ] Edge case: 10+ pane session shows "... +N more"
[ ] Edge case: terminal resize adjusts pane count
[ ] Edge case: error handling for dead panes
[ ] No regressions: existing functionality still works
[ ] Performance: startup <100ms, cached views <10ms
```

**When ALL items checked, output:**

```
<promise>SCREEN_SELECTION_COMPLETE</promise>
```

## Notes for Ralph Loop

- Each iteration should focus on ONE step at a time
- Verify compilation after each step before proceeding
- If stuck, output current status and blocking issue
- Test after each major change
- Don't skip verification steps
- Build incrementally, test frequently

## Max Iterations

Recommended: `--max-iterations 30`

This allows ~4-5 iterations per step for refinement and debugging.
