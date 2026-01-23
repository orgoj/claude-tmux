# tmuxclai Project

Universal AI-powered tmux control center for managing multiple AI agents (Claude, Gemini, Pi, and more).

## Development

- NEVER auto-install binaries to ~/bin - create `cp-bin.sh` script instead, let user test and approve
- prefer incremental changes over big bang refactors
- keep plan files modified (uncommitted) for multi-session work
- clean up compiler warnings before considering work done
- build release version for testing
- Rust strings: NEVER use byte slicing &str[..n], always use .chars().take(n).collect() for unicode safety
- think through algorithms practically: verify with concrete examples, don't assume operations preserve counts/properties
- temporary files: use ./tmp/ in project, never system /tmp/ (gets auto-deleted)
- bash commands: relative paths MUST start with ./ (hook requirement)

### CRITICAL: Ratatui Documentation Available

**ALWAYS consult ratatui documentation via rtfmbro MCP BEFORE implementing UI features!**

Project uses **ratatui 0.29** - complete documentation is available:

```bash
# Get README with quickstart and examples:
mcp__rtfmbro__get_readme package="ratatui/ratatui" version="==0.29" ecosystem="gh"

# Get documentation tree:
mcp__rtfmbro__get_documentation_tree package="ratatui/ratatui" version="==0.29" ecosystem="gh"

# Read specific docs (CHANGELOG, examples/README.md, etc.):
mcp__rtfmbro__read_files package="ratatui/ratatui" version="==0.29" ecosystem="gh" requests=[...]
```

**Key documentation sources:**
- README.md (379 lines) - quickstart, layout, widgets, styling
- examples/README.md (478 lines) - all widget examples with code
- CHANGELOG.md - breaking changes and new features

**MANDATORY workflow:**
1. Before implementing ANY UI feature → check examples/README.md for relevant example
2. Before using new widget/layout → read README.md for API patterns
3. When stuck → check CHANGELOG.md for version 0.29 changes

**Reason:** Prevents implementing outdated patterns, leverages official examples, ensures best practices.

### CRITICAL: tmux Command Specifics

**ALWAYS verify tmux commands return what you expect!**

```bash
# WRONG - returns only ACTIVE window panes:
tmux list-panes -t session

# CORRECT - returns ALL windows in session:
tmux list-windows -t session -F "#{window_index}\t#{window_name}\t#{pane_id}"

# For all panes across ALL sessions:
tmux list-panes -a -F "#{session_name}\t#{pane_id}\t..."

# For all panes in ONE window:
tmux list-panes -t session:window
```

**Lesson:** `list-panes -t session` is scoped to active window ONLY! Use `list-windows` to get all windows.

### Code Duplication - ZERO TOLERANCE

- **NO duplicate tmux command calls** - consolidate into single source of truth
- **NO duplicate data structures** for same concept (Pane vs PaneCapture)
- **NO duplicate capture methods** - ONE method with options
- **BUT: Single callsite ≠ redundant** - analyze return type, layer, param source first
  - Keep separate if: different return type, different architectural layer, dynamic params, different concern
  - Example: backend capture (String) vs UI formatting (Vec<String>) serve different purposes
- See `docs/code-review-tmux-duplication.md` for identified issues
- Refactoring plan: unified `fetch_tree()` method with filters

### Common Pitfalls

**1. Assuming tmux command behavior without testing:**
- ❌ WRONG: Assume `list-panes -t session` returns all panes
- ✅ CORRECT: Test manually first, verify actual output

**2. Implementing from memory/assumptions:**
- ❌ WRONG: "I think list-panes should work"
- ✅ CORRECT: Research current tmux docs, test commands

**3. Debug with file writes only:**
- ❌ WRONG: Write debug to files, hope they get created
- ✅ CORRECT: Add visible debug to UI (status bar), files are backup

**4. Not checking for duplications:**
- ❌ WRONG: Add new method because "it's easier"
- ✅ CORRECT: Check if similar method exists, consolidate

**5. Testing in wrong environment:**
- ❌ WRONG: Test ct-test (1 window) expecting multi-window behavior
- ✅ CORRECT: Use ct-multi (5 windows) for session preview tests

**6. Deleting legitimate abstractions as "duplication":**
- ❌ WRONG: Single callsite = redundant, delete it
- ✅ CORRECT: Analyze return type, architectural layer, parameter source before claiming duplication

**Identifying false duplication:**
- Keep methods separate if they have:
  1. Different return type (String vs Vec<String>)
  2. Different architectural layer (backend capture vs UI formatting)
  3. Dynamic parameters from later context (terminal height)
  4. Different concern (capture raw content vs format for display)

**7. Over-engineering when simplicity works:**
- ❌ WRONG: Fix complex cache invalidation logic
- ✅ CORRECT: Remove caching if it's not needed (tmux is fast)
- User prefers removing complexity over fixing it

## Git

- commits: use emoji prefixes (♻️ refactor, 📝 docs, ✨ feat, 🐛 fix, 💄 style)
- remotes: use meaningful names (e.g., author name `nielsgroen`) not generic `upstream`

## Testing

- **NEVER claim completion without runtime verification** - visual verification mandatory for UI features
- **testing is implementer's responsibility** - NEVER ask user to test your work
- test manually when automation is unstable - create comprehensive test procedures
- **NEVER kill test sessions!** Use scripts to reload, not kill and recreate
- test sessions: `ct-test` (main TUI test), `ct-multi` (multi-window test)
- test scripts:
  - `scripts/reload-test.sh` - reload claude-tmux in ct-test
  - `scripts/start-test-session.sh` - start ct-test if not exists
  - `scripts/setup-multi-test.sh` - setup ct-multi if not exists
- **tmux capture-pane: ALWAYS read FULL pane without tail/head**
  - `tmux capture-pane -t ct-test -p` - read FULL pane (correct)
  - `tmux capture-pane -t ct-test -p | tail -20` - WRONG! Misses content at top
  - Content may be at top with blank space below - tail will show nothing
- TUI testing: use tmux automation (send-keys + sleep + capture-pane), not manual attach
- recursive capture: watch for claude-tmux capturing its own pane (shows "mirror effect")
- ratatui: use Clear widget at frame level for complete cleanup
- **code review before commit is mandatory** - use superpowers:requesting-code-review skill, then Task tool with superpowers:code-reviewer subagent
- **review template requires**: BASE_SHA, HEAD_SHA, what was implemented, verification status
- **commit only after**: review approval with "APPROVED FOR COMPLETION" status

### Debug Workflow

**When UI doesn't behave as expected:**

1. **Add visible debug to status bar** (not just file writes):
   ```rust
   // In render_status_bar(), add to parts:
   if let Some(sel) = &app.selected {
       parts.push(format!("SEL:{:?}", sel));
   }
   ```

2. **Test actual tmux commands manually**:
   ```bash
   # Verify what command ACTUALLY returns:
   tmux list-windows -t ct-multi | wc -l
   tmux list-panes -t ct-multi | wc -l
   ```

3. **Use debug files in ./tmp/** (not /tmp/):
   ```rust
   let _ = OpenOptions::new()
       .create(true).write(true).truncate(true)
       .open("./tmp/debug.txt")
       .and_then(|mut f| writeln!(f, "value: {:?}", value));
   ```

4. **Check cache state** - caches may hold stale data after code changes:
   - Session preview cache persists across reloads
   - Use 'R' key to force refresh
   - Or clear cache on navigation/selection change

5. **Navigation testing**:
   ```bash
   # Navigate and check selection after each step
   tmux send-keys -t ct-test "j" && sleep 0.5 && cat ./tmp/debug.txt
   ```

### Systematic Debugging Workflow

**When investigating bugs, ALWAYS use this process** (from superpowers:systematic-debugging skill):

1. **Phase 1: Root Cause Investigation**
   - Gather evidence: What is broken? What works?
   - Test assumptions: Verify command behavior manually
   - Build timeline: When did it break? What changed?

2. **Phase 2: Pattern Analysis**
   - Compare working vs broken states
   - Identify differences
   - Test in correct environment (ct-multi for multi-window features)

3. **Phase 3: Single Hypothesis**
   - One testable hypothesis only
   - Predict specific outcome
   - Design minimal test

4. **Phase 4: Implementation**
   - Minimal fix targeting root cause
   - Verify fix in production environment
   - Document findings

**Anti-pattern:** Random fixes, implementation-first mindset, assuming behavior without testing.

## Architecture

### Code Structure

**src/tmux.rs** - tmux command wrappers
- `list_sessions()` - get all sessions with panes (calls `list-panes -a`)
- `capture_session_panes(session)` - get windows for session preview (calls `list-windows`)
- `capture_pane(id, lines, strip)` - get pane content
- **CRITICAL**: Multiple methods fetch overlapping data - see code-review doc for duplication issues

**src/app/mod.rs** - application state
- `App` struct - holds sessions, selection, caches
- `session_preview_cache` - caches window captures for multi-pane preview
- `update_preview()` - triggers preview refresh based on selection
- Navigation: `select_next()`, `select_prev()` - update `app.selected`

**src/ui/mod.rs** - rendering
- `render()` - main entry, calls all sub-renders
- `render_session_list()` - tree view with sessions/panes
- `render_preview()` - dispatches to session or single-pane preview
- `render_session_preview()` - multi-window side-by-side boxes
- `render_pane_box()` - single window box in multi-pane view

**src/session.rs** - data structures
- `Session { name, attached, panes }`
- `Pane { id, window_index, current_path, detected_tool, git_context }`
- NOTE: Missing Window abstraction - sessions have flat pane list

### Data Flow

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

### Design Principles

- prefer content-based detection over process-based detection
- trait-based extensibility for tool detectors (Claude, Gemini, Aider, etc.)

## Documentation

- user prefers complete documents over incremental validation - once design is clear, write full artifact
- **READ CLAUDE.md thoroughly at session start** - most corrections are already documented
- always check existing infrastructure first: scripts/, CLAUDE.md sections, tmux config before creating new solutions
- **user communicates in Czech** - interpret specific patterns accurately:
  - "ja to nechci videt" = stop showing proposals, switch to direct action mode
  - "neni lepsi...?" = immediate course correction needed, not justification
  - "chapes?" = user asking if I understand (not user's agreement)
  - "nejsou dulezite?" = rhetorical question, those things ARE important
  - "to tam neni pro srandu" = this exists for critical reasons, don't delete
  - **when user explains root cause clearly, act on it immediately** - don't continue rigid debugging process while ignoring their direct explanation
- **user prefers direct action** - when explicitly requested, skip proposals and modify files directly
- **Critical Lessons sections are sacred** - NEVER delete or minimize these sections, earned through painful debugging
- **plan quality standards**: comprehensive execution details, link to source docs, include architectural reasoning, realistic effort estimates
- **review before implementation** - architectural analysis prevents hours of rework and preserves proper design

## External Skills Feedback

**superpowers:brainstorming:**
- User feedback: "Present design in sections" step can be too rigid
- Adapt presentation to user preference based on context and user responses
- Note: External skill cannot be edited, documented here as project observation

## Ralph Loop Autonomous Refactoring

**When to use Ralph Loop:**
- Multi-step refactoring with 3+ related tasks
- Systematic code elimination or consolidation
- Tasks requiring iteration and self-correction

**Ralph Loop prompt structure (in TODO.md or similar):**
```markdown
# PROMPT: [Task Name]

**OBJECTIVE**: [Clear goal]

**YOUR MISSION**: [What to do iteratively]

## Task Progress Tracking
- [ ] Task #1: Description
- [ ] Task #2: Description
...

## Critical Lessons & Requirements
[Must-follow rules from previous debugging]

## Testing Checklist
[Verification steps]

## COMPLETION CRITERIA
When ALL true, output `<promise>TAG</promise>`:
- [ ] All tasks completed
- [ ] All tests passing
- [ ] Code review approved
```

**Launch Ralph Loop:**
```bash
/ralph-loop:ralph-loop "@TODO.md" --completion-promise "REFACTOR-COMPLETE" --max-iterations 50
```

**Pattern:** Works autonomously through checklist, uses TodoWrite for progress tracking, outputs completion promise when criteria met.

## Project Context

**tmuxclai** - Universal AI-powered tmux control center

- **Origins**: Inspired by nielsgroen/claude-tmux and mickaelperrin/claude-tmux fork
- **Divergence**: Now a completely separate project with multi-AI vision
- **Repository**: https://github.com/orgoj/tmuxclai
- **Vision**: See IDEAS.md for complete roadmap
- Tree view design: docs/plans/2026-01-22-session-tree-design.md

This project has diverged significantly from claude-tmux. We maintain no backward compatibility and pursue a clean slate architecture focused on universal AI agent control.

## Quick Start Checklist

**Before starting ANY work:**

1. ✅ Read this CLAUDE.md completely
2. ✅ Check `docs/` for existing plans/designs
3. ✅ Review `docs/code-review-tmux-duplication.md` for known issues
4. ✅ Verify test sessions exist: `./scripts/setup-multi-test.sh`
5. ✅ Build release: `cargo build --release`
6. ✅ Review global CLAUDE.md rules (tool selection, grep vs bash grep, relative paths)
7. ✅ Check if Ralph Loop is appropriate (3+ related tasks = yes)

**During development:**

1. ✅ Test tmux commands manually BEFORE coding
2. ✅ Check for duplicate methods BEFORE adding new ones
3. ✅ Add visible debug to UI, not just files
4. ✅ Test with ct-multi (5 windows), not just ct-test (1 window)
5. ✅ Use `./scripts/reload-test.sh` for testing, never kill sessions
6. ✅ NEVER delete Critical Lessons sections without explicit user approval
7. ✅ Mark todos completed IMMEDIATELY after each task (not batched)

**Before claiming done:**

1. ✅ Visual verification in actual TUI
2. ✅ Remove ALL debug code
3. ✅ Build release and test again
4. ✅ Update relevant docs/plans with findings
5. ✅ Run `cargo clippy` and fix warnings
6. ✅ Run code review skill (superpowers:requesting-code-review)
7. ✅ Commit only after review approval

<!-- BEGIN FLOW-NEXT -->
## Flow-Next

This project uses Flow-Next for task tracking. Use `.flow/bin/flowctl` instead of markdown TODOs or TodoWrite.

**Quick commands:**
```bash
.flow/bin/flowctl list                # List all epics + tasks
.flow/bin/flowctl epics               # List all epics
.flow/bin/flowctl tasks --epic fn-N   # List tasks for epic
.flow/bin/flowctl ready --epic fn-N   # What's ready
.flow/bin/flowctl show fn-N.M         # View task
.flow/bin/flowctl start fn-N.M        # Claim task
.flow/bin/flowctl done fn-N.M --summary-file s.md --evidence-json e.json
```

**Rules:**
- Use `.flow/bin/flowctl` for ALL task tracking
- Do NOT create markdown TODOs or use TodoWrite
- Re-anchor (re-read spec + status) before every task

**More info:** `.flow/bin/flowctl --help` or read `.flow/usage.md`
<!-- END FLOW-NEXT -->
