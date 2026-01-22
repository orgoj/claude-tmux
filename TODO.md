# TODO - claude-tmux

**Last Updated**: 2026-01-22 20:45
**Session**: ce42b2b2-688b-4126-8564-77da29e18d01

## Priority 1: Code Duplication Refactor (Technical Debt)

**Context**: Session preview feature funguje, ale má 6 kritických duplikací identifikovaných v code review.

**Reference**: `docs/code-review-tmux-duplication.md`

### Critical (Must Fix Before Next Release)

#### 1. Unify Pane Capture Methods
**Status**: ✅ **COMPLETED** (2026-01-22)

**Summary**: Removed `capture_pane_content()` duplication, kept `prepare_pane_content()` as UI helper.

**Changes**:
- Replaced `capture_pane_content()` call with `capture_pane(&pane_id, usize::MAX, false)`
- Removed redundant `capture_pane_content()` method (lines 268-280)
- Kept `prepare_pane_content()` (UI layer helper - different concern)
- Unified capture uses `-J -e` flags consistently

**Testing**: Session preview verified in ct-multi (5 windows) - all working ✅

**Reference**: `.flow/plans/refactor-pane-capture-duplication.md`, epic fn-1-c3b

---

#### 2. Consolidate Session Fetching
**Problem**: `Tmux::list_sessions()` voláno ze 4 míst:
- `App::new()` - blocking init
- `App::start_background_loading()` - background thread
- `App::refresh_sessions()` - manual refresh
- `App::refresh()` - wrapper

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

**Files**: `src/tmux.rs`, `src/app/mod.rs` lines 157, 225, 439, 432

---

#### 3. Remove PaneCapture Duplication
**Problem**: 2 data struktury pro stejný koncept:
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

---

### Important (Should Fix in Next Sprint)

#### 4. Add Window-Level Abstraction
**Problem**: Session → Panes (flat list), chybí Window layer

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
- Window info není duplikován v každém pane
- Můžeš operovat na windows jako units
- Tree rendering nemusí rekonstruovat window groupings

**Files**: `src/session.rs`

---

#### 5. Implement Content Caching
**Problem**: Pane content se re-captures i když se nezmění

**Solution**:
- Cache pane content s timestamps
- Re-capture jen když pane ID se změní
- Smart invalidation při refresh

---

#### 6. Add Request Deduplication
**Problem**: Multiple refresh calls = duplicate subprocess calls

**Solution**:
- Track in-flight requests
- Deduplicate concurrent calls
- Return cached result if recent enough

---

### Nice to Have (Future Improvements)

7. **Batch Capture Optimization**: Single tmux call pro multiple panes
8. **Parallel Capture**: Use rayon/threading pro faster init
9. **Smart Refresh**: Only update changed sessions (compare pane IDs)

---

## Priority 2: AI Detection Bug at Startup

**Symptom**: Po startu AI-only filter ukazuje 0 panes i když tam AI panes jsou.

**Workaround**: Zmáčknout 'f' dvakrát nebo 'R' pro refresh → pak se AI panes objeví

**Possible Causes** (z debug status doc):
- Git context loading může být asynchronní, AI detection depends on it?
- Tool detection může být lazy/delayed
- Session preview cache může cachovat špatnou verzi bez AI detection

**TODO**:
- [ ] Zkontrolovat kdy a jak se volá `detect_tool()` pro panes
- [ ] Ověřit že AI detection běží PŘED prvním renderem
- [ ] Možná potřeba eager loading místo lazy
- [ ] Zkontrolovat jestli refresh (R key) opravuje problém
- [ ] Pokud ano, problém je v inicializaci, ne v detekci samotné

**Impact**: LOW (workaround existuje)

**Files**: `src/tmux.rs` lines 49-51 (detect_tool call), `src/app/mod.rs` (loading states)

---

## Architecture Notes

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

### Target Architecture (after refactor):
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

## Testing Checklist (Before Claiming Done)

From CLAUDE.md - **ALWAYS follow these steps:**

**Before starting work:**
1. ✅ Read CLAUDE.md completely
2. ✅ Check `docs/` for plans
3. ✅ Review `docs/code-review-tmux-duplication.md`
4. ✅ Verify test sessions: `./scripts/setup-multi-test.sh`
5. ✅ Build release: `cargo build --release`

**During development:**
1. ✅ Test tmux commands manually BEFORE coding
2. ✅ Check for duplicate methods BEFORE adding
3. ✅ Add visible debug to UI (not just files)
4. ✅ Test with ct-multi (5 windows), not ct-test (1 window)
5. ✅ Use `./scripts/reload-test.sh`, never kill sessions

**Before claiming done:**
1. ✅ Visual verification in actual TUI
2. ✅ Remove ALL debug code
3. ✅ Build release and test again
4. ✅ Update docs with findings
5. ✅ Run `cargo clippy` and fix warnings

---

## Critical Lessons (from this session)

### tmux Command Scoping:
```bash
# WRONG - returns only ACTIVE window panes:
tmux list-panes -t session

# CORRECT - returns ALL windows:
tmux list-windows -t session -F "#{window_index}\t#{window_name}\t#{pane_id}"
```

### ZERO Duplication Tolerance:
- User má ZERO toleranci pro duplikace
- Před přidáním nové metody → check jestli podobná existuje
- Konsolidovat do single source of truth

### Testing Discipline:
- NEVER kill test sessions (ct-test, ct-multi)
- ALWAYS use `./scripts/reload-test.sh`
- Test in correct environment (ct-multi for multi-window features)
- Verify tmux commands manually BEFORE coding

---

## Reference Documents

- **Code Review**: `docs/code-review-tmux-duplication.md` - complete duplication analysis
- **Debug Status**: `docs/plans/2026-01-22-session-selection-debug-status.md` - root cause & fix
- **CLAUDE.md**: Complete development guidelines, architecture, pitfalls
- **Session Diary**: `.claude/diary/2026-01-22-16-35-fa350a71-b06a-4a08-a316-a7f49c599a6e.md`

---

## Quick Win Checklist for Next Session

**Option A: Quick Consolidation (2-3 hours)**
1. Remove `capture_pane_content()` - use `capture_pane()` everywhere
2. Integrate `prepare_pane_content()` into `capture_pane()`
3. Test that session preview still works

**Option B: Proper Refactor (1 day)**
1. Design `fetch_tree()` API
2. Implement unified data fetching
3. Add Window abstraction
4. Remove PaneCapture, extend Pane
5. Update all callers
6. Comprehensive testing

**Recommendation**: Start with Option A (remove low-hanging duplication), then tackle Option B in separate session.
