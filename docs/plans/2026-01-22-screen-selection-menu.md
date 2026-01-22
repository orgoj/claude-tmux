# Screen Selection Menu Design

## Inspiration

Tmux built-in `choose-tree -Zw` (bind-key C-x):
- Tree view of sessions with windows as children
- **Preview panel showing ALL panes of selected session/window side by side**
- Each pane has a label box (e.g., `0:s8`, `1:s9`)
- Actions available on selected item (rename, kill, etc.)

## Goal

Implement similar "screen selection" view in claude-tmux:
- When session is selected, show ALL its panes side by side in preview area
- Label each pane with window:pane index
- Provide action menu for session-level operations (rename, etc.)

## Current State

Currently preview shows:
- Content of ONE selected pane (captured via `tmux capture-pane`)
- Works pane-by-pane, not session-level

## Desired Features

### 1. Multi-Pane Preview

When a SESSION header is selected (not a pane):
- Show all panes of that session side by side
- Each pane in a bordered box with label
- Scale/truncate content to fit available width
- Similar to tmux choose-tree preview

### 2. Session-Level Actions

When session header is selected, action menu should show:
- Rename session
- Kill session (all windows/panes)
- Attach/detach
- New window in session

### 3. Visual Layout

```
┌─ Session: SCX ─────────────────────────────────────────────────────────────┐
│ ┌──0:s8──────┐ ┌──1:s9──────┐ ┌──2:o1──────┐ ┌──3:o2──────┐ ┌──4:ssh────┐ │
│ │ root@s8:~# │ │ root@s9:~# │ │ root@o1:~# │ │ root@o2:~# │ │ root@l2:~#│ │
│ │            │ │            │ │            │ │            │ │           │ │
│ └────────────┘ └────────────┘ └────────────┘ └────────────┘ └───────────┘ │
└────────────────────────────────────────────────────────────────────────────┘
```

## Key Questions for Brainstorm

1. **Selection model**: Currently we select panes. Should we also allow selecting session headers?
   - Option A: Two-level selection (session OR pane)
   - Option B: Separate "session view" mode triggered by key

2. **Preview switching**: How to switch between pane preview and multi-pane preview?
   - Option A: Automatic based on what's selected
   - Option B: Toggle key (e.g., `v` for view mode)

3. **Pane arrangement in preview**:
   - How many panes fit? Dynamic based on terminal width?
   - Scroll horizontally if too many panes?
   - Minimum pane width for readability?

4. **Capture strategy**:
   - Capture all panes at once? (expensive)
   - Capture on-demand when session selected?
   - Cache captured content?

5. **Action menu scope**:
   - Different actions for session vs pane selection?
   - Or unified action menu with context-aware options?

## Technical Considerations

- `tmux capture-pane` for each pane content
- ratatui `Block` widgets for bordered pane boxes
- `Layout::horizontal` for side-by-side arrangement
- May need to scale/truncate pane content (take last N lines, limit width)

## References

- Tmux choose-tree: `man tmux` → choose-tree command
- Current preview: `src/ui/mod.rs` → `render_preview()`
- Current selection: `src/app/mod.rs` → `selected`, `visible_panes()`

## Development Workflow (from previous session)

### Testing Setup

1. **Test session**: Create dedicated `ct-test` session for testing
   ```bash
   ./scripts/start-test-session.sh
   ```

2. **Reload after changes**:
   ```bash
   cargo build --release
   ./scripts/reload-test.sh  # quits old instance, starts new one
   ```

3. **Capture screen for verification**:
   ```bash
   tmux capture-pane -t ct-test -p
   tmux capture-pane -t ct-test -p | tail -20  # last 20 lines
   ```

### Key Lessons Learned

1. **Recursive capture issue**: When selected pane IS the pane running claude-tmux, preview shows recursive UI ("mirror effect"). Solution: detect `current_pane` and show message instead.

2. **Stale content rendering**: When list shrinks (filter toggle), old content stays on screen. Solution: `Clear` widget at frame level in `render()`.

3. **tmux capture-pane**: Use `-p` for stdout, `-S 0` for visible area only (no scrollback).

4. **Test with real sessions**: Need multiple sessions with different states (AI/non-AI, multiple panes, attached/detached) to verify UI properly.

5. **Navigation testing**: Test with `j`/`k` and arrow keys, test filter toggle `f`, test going to end of list.

### Scripts Available

- `scripts/start-test-session.sh` - Create ct-test session
- `scripts/reload-test.sh` - Rebuild and restart in ct-test
- `scripts/cp-bin.sh` - Copy binary to ~/bin (user approval)

## Implementation Status

- [ ] Brainstorm session (next run)
- [ ] Design decisions
- [ ] Implementation
- [ ] Testing
