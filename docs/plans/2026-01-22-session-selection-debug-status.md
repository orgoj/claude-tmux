# Session Selection Debug Status

**Date:** 2026-01-22
**Issue:** Multi-pane preview neukazuje více sloupců

## Symptom

Když je vybraný ct-multi session header (▸ ct-multi):
- ✅ Marker ▸ se zobrazuje správně na session header
- ✅ Session header je zvýrazněný
- ❌ **Preview ukazuje pouze JEDEN pane místo 5 vedle sebe**
- Preview ukazuje: "4:0 (ssh-l2)" s obsahem posledního pane
- Mělo by ukázat: 5 boxů vedle sebe (0:0, 1:0, 2:0, 3:0, 4:0)

## Terminal Info

- Terminal velikost: 141x51 (dostatečně široký pro 5 sloupců)
- Test session: ct-multi má 5 windows (panes)
- MIN_WIDTH v kódu: 20 znaků → mělo by se vejít 7 sloupců

## Root Cause Hypotéza

`render_session_preview()` se pravděpodobně **NEVOLÁ vůbec**.

### Důkaz:
1. Debug soubory se nevytvářejí (ani dispatch-debug.txt, ani preview-debug.txt)
2. Preview ukazuje single-pane obsah (title "4:0 (ssh-l2)")
3. To znamená že `render_preview()` volá single-pane cestu, ne session preview

### Možné příčiny:

**A) `app.selected` NENÍ `Selection::Session` když je session header selected**
- Navigation kód může chybně nastavovat selection
- Render kód může číst starou hodnotu selection

**B) Dispatch logika má chybu**
- Match pattern nefunguje správně
- Early return nefunguje

**C) Working directory issue**
- Debug soubory se vytvářejí, ale na jiném místě
- Absolutní cesty také nefungovaly

## Debug Strategie

### Provedeno:
1. ✅ Přidal jsem debug output do `render_preview()` dispatch
2. ✅ Přidal jsem debug output do `render_session_preview()`
3. ✅ Přidal jsem debug output do navigation (`select_next`, `select_prev`)
4. ✅ Vytvořil jsem ./tmp/ adresář v projektu
5. ✅ Zkusil jsem absolutní cesty

### Problém:
- Debug soubory se nevytvářejí vůbec
- Nelze určit co se děje interně

### Co zkusit dál:

**Option 1: Použít eprintln! místo file write**
```rust
eprintln!("DEBUG: app.selected = {:?}", app.selected);
```
- Output půjde do tmux pane
- Může rozbít TUI ale uvidíme co se děje

**Option 2: Přidat visible indicator do UI**
- Zobrazit app.selected v status baru
- Zobrazit pane_count v preview title

**Option 3: Unit test**
- Napsat test který volá `visible_tree_items()`
- Ověřit že session headers jsou v tree
- Ověřit že navigation správně mění selection

**Option 4: Code review místo debug**
- Projít kód systematicky
- Najít kde může být nesoulad mezi visual selection a `app.selected`

## Současný Kód

### Navigation (src/app/mod.rs:627-632)
```rust
self.selected = Some(match &items[next_idx] {
    TreeItem::Session { name, .. } => Selection::Session(name.clone()),
    TreeItem::Pane { id, .. } => Selection::Pane(id.clone()),
});
```
- Vypadá správně

### Dispatch (src/ui/mod.rs:706-714)
```rust
match &app.selected {
    Some(crate::app::Selection::Session(session_name)) => {
        render_session_preview(frame, app, session_name, content_area);
        return;
    }
    Some(crate::app::Selection::Pane(_)) | None => {
        // Fall through to single-pane preview
    }
}
```
- Vypadá správně

### Session Marker Rendering (src/ui/mod.rs:228)
```rust
let session_marker = if session_selected { "▸" } else { " " };
```
- Používá `session_selected` který kontroluje `app.selected`
- Marker SE zobrazuje → znamená že někdy `app.selected` JE `Selection::Session`

## Contradiction!

**Marker ▸ se zobrazuje** → znamená že v render_session_list(), `app.selected` JE `Selection::Session`

**Preview ukazuje single pane** → znamená že v render_preview(), `app.selected` NENÍ `Selection::Session`

### Možné vysvětlení:

1. **Render order issue**: render_session_list() se volá před render_preview(), možná se selection mění mezitím?

2. **Multiple renders per frame**: TUI framework může volat render vícekrát, selection se mění mezi voláními?

3. **Borrow checker workaround**: Někde v kódu může být `std::mem::take()` nebo podobně co mění selection?

4. **Update timing**: Navigation mění selection, ale render použije starou hodnotu?

## Next Steps

1. Přidat visible debug output do UI (status bar nebo preview title)
2. Zobrazit aktuální `app.selected` přímo v TUI
3. Porovnat hodnotu v render_session_list vs render_preview

## Files Modified (s debug kódem)

- src/app/mod.rs - navigation debug
- src/ui/mod.rs - dispatch a preview debug
- scripts/reload-test.sh - improved reload
- tmp/ - debug output directory

## Additional Issues (TODO)

### AI Detection v Sessions

**Symptom:**
- Na začátku po startu AI-only filtr ukazuje 0 panes
- Později se AI panes objeví (možná po refreshi nebo po chvíli)
- AI detekce v session context není spolehlivá

**Possible Causes:**
- Git context loading může být asynchronní, AI detection depends on it?
- Tool detection může být lazy/delayed
- Session preview cache může cachovat špatnou verzi bez AI detection

**TODO:**
- Zkontrolovat kdy a jak se volá `detect_tool()` pro panes
- Ověřit že AI detection běží před prvním renderem
- Možná potřeba eager loading místo lazy
- Zkontrolovat jestli refresh (R key) opravuje problém
- Pokud ano, problém je v inicializaci, ne v detekci samotné

**Impact:** LOW - workaround je zmáčknout 'f' dvakrát nebo 'R' pro refresh

## ROOT CAUSE FOUND (2026-01-22 16:20)

### Actual Problem: `list-panes -t session` Returns Only Active Window

**Evidence:**
1. ✅ `render_session_preview()` IS being called
2. ✅ Debug files show dispatch works: `app.selected = Some(Session("cc-cca-contimex"))`
3. ✅ Preview debug shows: `panes.len() = 1` for sessions with 1 pane
4. ❌ **`tmux list-panes -t session` returns ONLY active window panes!**

```bash
# Problem: list-panes -t session returns only active window
tmux list-panes -t ct-multi
%22\t4\t0\tssh-l2    # Only window 4 (active window)!

# Solution: list-windows -t session returns ALL windows
tmux list-windows -t ct-multi -F "#{window_index}\t#{window_name}\t#{pane_id}"
0\ts8\t%18
1\ts9\t%19
2\to1\t%20
3\to2\t%21
4\tssh-l2\t%22        # All 5 windows!
```

**Root Cause:**
- `Tmux::capture_session_panes()` used `list-panes -t session`
- This command returns panes only from ACTIVE window, not all windows
- Should use `list-windows -t session` to get all windows

## FIX APPLIED (2026-01-22 16:30)

**File:** `src/tmux.rs:223-266`

**Change:**
```rust
// BEFORE (wrong):
tmux list-panes -t session  // Returns only active window panes

// AFTER (correct):
tmux list-windows -t session  // Returns all windows with their pane IDs
```

**Result:** ✅ **VERIFIED WORKING**

```
DEBUG render_session_preview:
  panes.len() = 5
  area.width = 141
  available_width = 139
  pane_count = 5
```

Visual verification: ct-multi session now shows **5 boxes side-by-side** with content from all 5 windows.

## Závěr

✅ **Feature opravena a funguje!**
- Session preview nyní správně ukazuje všechny windows v session
- Každý window má vlastní box s obsahem
- Preview automaticky počítá kolik boxů se vejde na šířku obrazovky

**Remaining Issues:**
- Code duplication (viz `docs/code-review-tmux-duplication.md`) - refactor recommended but not blocking
- AI detection má problém při startu - samostatný bug k vyřešení později
