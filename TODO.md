# PROMPT: Eliminate All Code Duplications in claude-tmux

**OBJECTIVE**: Complete refactoring to eliminate all 6 critical code duplications identified in code review.

**CONTEXT**:
- Session preview feature works but has 6 critical duplications documented in `docs/code-review-tmux-duplication.md`
- This is a multi-step refactoring requiring systematic elimination of all duplication
- Each task builds on previous ones - follow order strictly
- User has ZERO tolerance for code duplication

**YOUR MISSION**:
Work through ALL 6 tasks iteratively until COMPLETE. Each iteration, pick the next uncompleted task, implement it, test it, and mark it done. Continue until ALL tasks are ✅.

---

## Task Progress Tracking

### Critical Tasks (Must Complete All)

#### ✅ Task #1: Unify Pane Capture Methods
**Status**: COMPLETED (2026-01-22)
- Removed `capture_pane_content()` duplication
- Kept `prepare_pane_content()` as UI helper (different concern)
- Verified in ct-multi (5 windows) - all working

#### ⬜ Task #2: Consolidate Session Fetching
**Problem**: `Tmux::list_sessions()` called from 4 places:
- `App::new()` (src/app/mod.rs:157) - blocking init
- `App::start_background_loading()` (src/app/mod.rs:225) - background thread
- `App::refresh_sessions()` (src/app/mod.rs:439) - manual refresh
- `App::refresh()` (src/app/mod.rs:432) - wrapper

**Solution**: Create single `Tmux::fetch_tree(options)` method:
```rust
pub struct FetchOptions {
    pub include_content: bool,
    pub content_lines: usize,
    pub session_filter: Option<String>,
    pub capture_flags: CaptureFlags,
}

pub fn fetch_tree(options: FetchOptions) -> Result<TmuxTree> {
    // Single tmux call with comprehensive format
    // Optional batch-capture pane content
    // Returns complete hierarchical structure
}
```

**Requirements**:
- Design and implement `fetch_tree()` in `src/tmux.rs`
- Replace all 4 callsites in `src/app/mod.rs`
- Test in ct-multi (5 windows) using `./scripts/reload-test.sh`
- Verify no regressions in session loading
- Run `cargo clippy` and fix warnings

---

#### ⬜ Task #3: Remove PaneCapture Duplication
**Problem**: 2 data structures for same concept:
- `Pane` (session.rs) - full metadata: id, window_index, current_path, detected_tool, git_context
- `PaneCapture` (app.rs) - subset: id, window_index, window_name, content

**Solution**:
```rust
// Remove PaneCapture struct completely
// Add optional content field to Pane:
pub struct Pane {
    pub id: String,
    pub index: usize,
    pub window_index: usize,
    pub window_name: String,
    pub current_path: PathBuf,
    pub detected_tool: Option<DetectedTool>,
    pub git_context: Option<GitContext>,
    pub content: Option<String>,  // Add this
}
```

**Files**: `src/app/mod.rs` lines 59-65, `src/session.rs`

**Requirements**:
- Remove `PaneCapture` struct from src/app/mod.rs
- Add `content: Option<String>` field to `Pane` in src/session.rs
- Update all code using `PaneCapture` to use `Pane` instead
- Test session preview still works
- Verify compilation with `cargo build --release`

---

#### ⬜ Task #4: Add Window-Level Abstraction
**Problem**: Session → Panes (flat list), missing Window layer

**Current**:
```rust
pub struct Session {
    pub name: String,
    pub attached: bool,
    pub panes: Vec<Pane>,  // Flat list, window hierarchy lost
}
```

**Target**:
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
```

**Impact**:
- Window info not duplicated in each pane
- Can operate on windows as units
- Tree rendering doesn't reconstruct window groupings

**Files**: `src/session.rs`

**Requirements**:
- Add `Window` struct to src/session.rs
- Change `Session.panes` to `Session.windows`
- Update all code accessing panes to go through windows
- Update rendering code to use proper hierarchy
- Test with ct-multi (multiple windows per session)

---

#### ⬜ Task #5: Implement Content Caching
**Problem**: Pane content re-captured even when unchanged

**Solution**:
- Cache pane content with timestamps
- Re-capture only when pane ID changes
- Smart invalidation on refresh

**Requirements**:
- Add content cache to App state
- Implement cache lookup before capture
- Add cache invalidation on session refresh
- Test that repeated navigation doesn't re-capture
- Verify 'R' key still forces refresh

---

#### ⬜ Task #6: Add Request Deduplication
**Problem**: Multiple refresh calls = duplicate subprocess calls

**Solution**:
- Track in-flight requests
- Deduplicate concurrent calls
- Return cached result if recent enough

**Requirements**:
- Add in-flight request tracking
- Implement deduplication logic
- Test concurrent refresh scenarios
- Verify performance improvement

---

## Architecture Context

### Current Data Flow:
```
list_sessions() → Vec<Session>
  ↓ (on selection change)
update_preview()
  ↓ (if Session selected)
get_or_capture_session_panes() → cache or fetch
  ↓
capture_session_panes() → tmux list-windows → Vec<PaneCapture>
  ↓
render_session_preview() → show N boxes side-by-side
```

### Target Architecture (after all tasks complete):
```
fetch_tree(options) → TmuxTree
  ↓ (single call)
Session → Window → Pane (with optional content)
  ↓
Cache by session/window/pane ID
  ↓
Render from cached tree
```

---

## Critical Lessons & Requirements

### tmux Command Scoping:
```bash
# WRONG - returns only ACTIVE window panes:
tmux list-panes -t session

# CORRECT - returns ALL windows:
tmux list-windows -t session -F "#{window_index}\t#{window_name}\t#{pane_id}"
```

### ZERO Duplication Tolerance:
- Check for existing similar methods BEFORE adding new code
- Consolidate to single source of truth
- Don't delete legitimate abstractions (different return types/layers/concerns are OK)

### Testing Discipline:
- NEVER kill test sessions (ct-test, ct-multi)
- ALWAYS use `./scripts/reload-test.sh`
- Test with ct-multi (5 windows) for multi-window features
- Verify tmux commands manually BEFORE coding
- Visual verification in actual TUI is MANDATORY

---

## Testing Checklist (Apply to Each Task)

**Before starting each task:**
1. ✅ Read CLAUDE.md completely
2. ✅ Check `docs/code-review-tmux-duplication.md`
3. ✅ Verify test sessions exist: `./scripts/setup-multi-test.sh`
4. ✅ Build current version: `cargo build --release`

**During development:**
1. ✅ Test tmux commands manually BEFORE coding
2. ✅ Check for duplicate methods BEFORE adding
3. ✅ Add visible debug to UI if needed (not just files)
4. ✅ Test with ct-multi (5 windows)
5. ✅ Use `./scripts/reload-test.sh`, never kill sessions

**Before marking task done:**
1. ✅ Visual verification in actual TUI
2. ✅ Remove ALL debug code
3. ✅ Build release and test again: `cargo build --release`
4. ✅ Run `cargo clippy` and fix ALL warnings
5. ✅ Update task status above to ✅

---

## Reference Documents

- **Code Review**: `docs/code-review-tmux-duplication.md` - complete duplication analysis
- **CLAUDE.md**: Complete development guidelines, architecture, testing procedures
- **Previous work**: `.flow/plans/refactor-pane-capture-duplication.md` (Task #1)

---

## Additional Context (Not Part of Main Refactor)

### Priority 2: AI Detection Bug at Startup
**Symptom**: After startup, AI-only filter shows 0 panes even when AI panes exist
**Workaround**: Press 'f' twice or 'R' to refresh → AI panes appear
**Impact**: LOW (workaround exists)
**Files**: `src/tmux.rs` lines 49-51 (detect_tool call), `src/app/mod.rs` (loading states)

**Investigation needed** (after main refactor):
- Check when `detect_tool()` is called for panes
- Verify AI detection runs BEFORE first render
- May need eager loading instead of lazy
- Check if refresh (R key) fixes it (if yes, problem is initialization)

---

## COMPLETION CRITERIA

When ALL of the following are true, output `<promise>REFACTOR-COMPLETE</promise>`:

- [x] Task #1: Unify Pane Capture Methods - COMPLETED
- [ ] Task #2: Consolidate Session Fetching - COMPLETED
- [ ] Task #3: Remove PaneCapture Duplication - COMPLETED
- [ ] Task #4: Add Window-Level Abstraction - COMPLETED
- [ ] Task #5: Implement Content Caching - COMPLETED
- [ ] Task #6: Add Request Deduplication - COMPLETED
- [ ] All tasks tested in ct-multi (5 windows)
- [ ] `cargo build --release` succeeds with NO warnings
- [ ] `cargo clippy` passes with NO warnings
- [ ] Session preview works correctly
- [ ] All debug code removed
- [ ] `docs/code-review-tmux-duplication.md` updated with completion status

---

**Last Updated**: 2026-01-22 21:15
**Ralph Loop Ready**: YES - use with `--completion-promise "REFACTOR-COMPLETE" --max-iterations 50`
