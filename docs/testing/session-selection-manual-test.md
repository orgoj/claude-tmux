# Session Selection Manual Test Procedure

## Prerequisites

1. Build the release binary: `cargo build --release`
2. Ensure `ct-multi` test session exists: `./scripts/setup-multi-test.sh`
3. Start `claude-tmux` in a separate terminal

## Test 1: Session Header Selection

**Objective:** Verify session headers can be selected and display ▸ marker

**Steps:**
1. Press `f` to disable AI-only filter (show all panes)
2. Navigate with `j` to ct-multi session header (line should show just "ct-multi" without indentation)
3. **Expected:** ▸ marker appears on the ct-multi line
4. **Expected:** Session header line is highlighted with orange background

**Status:** ✅ Implemented

## Test 2: Multi-Pane Preview

**Objective:** Verify multi-pane preview shows when session header is selected

**Steps:**
1. With ct-multi session header selected (▸ ct-multi)
2. Look at the preview area (bottom section)
3. **Expected:** Preview shows multiple panes side-by-side in bordered boxes
4. **Expected:** Each pane box shows "window:pane (name)" as title
5. **Expected:** Each pane shows its content (echo commands from setup script)
6. **Expected:** If terminal is wide enough, see 2-5 panes side-by-side
7. **Expected:** If more panes than fit, see "... +N more" indicator

**Note:** If terminal is narrow (<40 chars wide per pane), may only show 1 pane

**Status:** ✅ Implemented, needs visual verification

## Test 3: Navigation Between Session and Panes

**Objective:** Verify navigation works correctly between session headers and panes

**Steps:**
1. Select ct-multi session header (▸ ct-multi)
2. Press `j` to navigate down
3. **Expected:** Selection moves to first pane (0:0) under ct-multi
4. **Expected:** Preview switches from multi-pane to single-pane view
5. Press `k` to navigate up
6. **Expected:** Selection moves back to ct-multi session header
7. **Expected:** Preview switches back to multi-pane view

**Status:** ✅ Implemented

## Test 4: Session Cache and Refresh

**Objective:** Verify session preview cache works and R key refreshes

**Steps:**
1. Select ct-multi session header
2. Wait for multi-pane preview to load
3. In another terminal, add content to one of the ct-multi panes:
   ```bash
   tmux send-keys -t ct-multi:0 "echo 'New content'" Enter
   ```
4. **Expected:** Preview doesn't update immediately (uses cache)
5. Press `R` to refresh
6. **Expected:** "Refreshed" message appears in status bar
7. **Expected:** Preview updates with new content

**Status:** ✅ Implemented

## Test 5: Session Actions Menu

**Objective:** Verify session-specific actions appear when session is selected

**Steps:**
1. Select ct-multi session header
2. Press `l` to open actions menu
3. **Expected:** Actions menu shows:
   - "Rename session"
   - "Kill session"
4. Press `Esc` to close menu

**Status:** ✅ Implemented

## Test 6: Session Rename Action

**Objective:** Verify session rename works from session selection

**Steps:**
1. Create test session: `tmux new-session -d -s test-rename`
2. In claude-tmux, press `f` if needed to show all sessions
3. Navigate to test-rename session header
4. Press `l` then select "Rename session"
5. Enter new name: "renamed-session"
6. Press Enter
7. **Expected:** Session appears with new name in list
8. Verify in terminal: `tmux list-sessions | grep renamed-session`

**Status:** ✅ Implemented

## Test 7: Session Kill Action

**Objective:** Verify session kill works from session selection

**Steps:**
1. With renamed-session still selected (from Test 6)
2. Press `l` then select "Kill session"
3. **Expected:** Session disappears from list
4. **Expected:** Status bar shows "Killed session 'renamed-session'"
5. Verify in terminal: `tmux list-sessions | grep renamed-session` (should be empty)

**Status:** ✅ Implemented

## Test 8: AI Filter with Sessions

**Objective:** Verify AI-only filter works correctly with session headers

**Steps:**
1. Press `f` to enable AI-only filter
2. **Expected:** Only sessions with AI panes are shown
3. **Expected:** ct-multi is hidden (no AI tools)
4. **Expected:** cc-claude-tmux is shown (has Claude AI tool)
5. Navigate to a visible session header with AI panes
6. **Expected:** Can select session header
7. **Expected:** Multi-pane preview shows only AI panes

**Status:** ✅ Implemented

## Success Criteria

All tests should pass with expected behavior:

- [ ] Session headers can be selected (▸ marker visible)
- [ ] Multi-pane preview displays when session header selected
- [ ] Navigation works between sessions and panes
- [ ] Preview switches correctly between multi-pane and single-pane
- [ ] Cache mechanism works and R key refreshes
- [ ] Session actions menu shows session-specific actions
- [ ] Rename session action works
- [ ] Kill session action works
- [ ] AI filter correctly filters sessions and session previews

## Known Limitations

1. **Terminal Width:** Multi-pane preview requires sufficient width (~40 chars per pane). On narrow terminals, may show only 1 pane even when multiple exist.

2. **Cache Timing:** Session preview cache may take a moment to populate on first selection. If "Loading..." appears briefly, this is expected.

## Troubleshooting

**Issue:** Multi-pane preview not showing, only shows single pane

**Possible causes:**
- Terminal too narrow (resize to at least 120 characters wide)
- Cache not yet populated (wait 1 second or press R to refresh)
- Only one pane in session (create more windows with `tmux new-window`)

**Issue:** Navigation stuck on session header

**Possible causes:**
- AI-only filter is on and session has no AI panes (press `f` to disable filter)
- Session has no panes (verify with `tmux list-panes -t session-name`)
