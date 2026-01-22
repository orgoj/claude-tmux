# Debugging Session - Zombie Text in Preview Area

## Problem Statement
Při zavření dialogů (nebo i bez nich) se v preview area zobrazují "zombie" znaky - fragmenty starého obsahu které se nevyčistí.

**Klíčové pozorování:** I když preview obsahuje **pouze pevný text** `"(This is the current pane where claude-tmux is running)"`, zombie znaky se tam **STÁLE objevují**. To znamená že problém není ve špatných datech, ale v **nedokonalém vykreslování/čištění**.

## Co bylo zjištěno

### 1. Cachování NEBYLO hlavní příčina
- Odstraněno `pane_content_cache` - teď vždy čteme fresh data z tmux
- `session_preview_cache` pořád existuje ale vždy se přepisuje (nikdy se nepoužívá cache check)
- Zombie texty zůstaly i po odstranění cache

### 2. Alternate Screen Buffer obsahuje starý obsah
- `terminal.clear()` při startu částečně pomáhá
- Ale BEZ alternate screen (disabled) zombie texty **zmizely**
- S alternate screen zombie texty **zůstávají**

### 3. Clear widget nefunguje jak má
Vyzkoušeno:
- `frame.render_widget(Clear, area)` na začátku `render()` - **nefunguje**
- `frame.render_widget(Clear, area)` v `render_preview()` - **nefunguje**
- `frame.render_widget(Clear, area)` v `render_session_list()` - **nefunguje**
- `frame.render_widget(Clear, inner)` v `render_pane_box()` - **pomáhá trochu** ale nestačí

### 4. Současný stav kódu

**src/main.rs:**
```rust
// CRITICAL: Clear terminal at startup to remove stale content from alternate screen buffer
terminal.clear()?;
```

**src/ui/mod.rs:**
- `render()` - NEMÁ Clear na začátku (odstraněno)
- `render_session_list()` - MÁ Clear na začátku
- `render_preview()` - MÁ Clear na začátku
- `render_pane_box()` - MÁ Clear pro inner area

**src/app/mod.rs:**
- `update_preview()` - cachování odstraněno, vždy čte fresh data
- `get_or_capture_session_panes()` - vždy přepisuje cache (nikdy nepoužívá check)

### 5. Testovací pozorování

**Bez alternate screen:**
```bash
# Vypnuto: stdout().execute(EnterAlternateScreen)?;
```
→ Žádné zombie texty! Vše funguje čistě.

**S alternate screen:**
→ Zombie texty se objevují i po `terminal.clear()` při startu.

## Hypotézy

### Hypotéza #1: Ratatui differential rendering + alternate screen
Ratatui používá differential rendering - renderuje jen změny. Když:
1. Dialog se vykreslí do alternate screen bufferu
2. Dialog se zavře
3. Clear widget se zavolá
4. Ale ratatui diff engine neví že tam BYLA nějaká oblast která potřebuje vyčištění

**Řešení:** Vynutit full redraw po zavření dialogu?

### Hypotéza #2: Clear widget v ratatui 0.29 má bug
Clear widget možná nefunguje správně s alternate screen v této verzi ratatui.

**Řešení:**
- Upgrade na novější ratatui?
- Nebo explicitně volat `terminal.clear()` po zavření dialogu?

### Hypotéza #3: Layout změny nedostatečně čistí
Když se layout mění (otevření/zavření dialogu), staré oblasti zůstávají "špinavé".

**Řešení:**
- Clear celý frame před každým renderem?
- Ale to způsobuje blikání (už zkoušeno)

## Co zkusit dále

### Option A: Clear po zavření dialogu
V `src/input.rs` kde se zavírá dialog (Escape key), přidat:
```rust
app.mode = Mode::Normal;
// Force full clear after closing dialog
terminal.clear()?;
```

**Problém:** input handler nemá přístup k `terminal` objektu.

### Option B: Flag pro full redraw
```rust
pub struct App {
    pub needs_full_clear: bool,
    // ...
}

// V input.rs:
app.mode = Mode::Normal;
app.needs_full_clear = true;

// V main.rs:
if app.needs_full_clear {
    terminal.clear()?;
    app.needs_full_clear = false;
}
terminal.draw(|frame| ui::render(frame, &mut app))?;
```

### Option C: Vypnout alternate screen trvale
```rust
// main.rs - zakomentovat:
// stdout().execute(EnterAlternateScreen)?;
// stdout().execute(LeaveAlternateScreen)?;
```

**Nevýhoda:** UI zůstane v terminálu po ukončení aplikace.

**Výhoda:** Zombie texty zmizí (ověřeno).

### Option D: Upgrade ratatui na novější verzi
Současná verze: `ratatui = "0.29"`

Zkontrolovat CHANGELOG zda novější verze nemají fix pro Clear widget.

### Option E: Render celý frame jako Clear + widgets
Místo samostatného Clear widgetu, použít Block widget s výplní:

```rust
fn render(frame: &mut Frame, app: &mut App) {
    let area = frame.area();

    // Render background block to clear everything
    let bg = Block::default().style(Style::default().bg(Color::Reset));
    frame.render_widget(bg, area);

    // Then render normal UI
    // ...
}
```

## Doporučení pro další session

1. **Nejrychlejší fix:** Option B - flag pro full clear po zavření dialogu
2. **Nejčistší řešení:** Option D - upgrade ratatui + zjistit zda mají fix
3. **Workaround:** Option C - vypnout alternate screen (funguje, ale nechápe se UI)

## Soubory které třeba upravit

- `src/main.rs` - main loop, terminal.clear() calls
- `src/input.rs` - handling Escape key, zavírání dialogů
- `src/app/mod.rs` - App struct, flags
- `src/ui/mod.rs` - rendering, Clear widget usage

## Reference

- Ratatui docs: Clear widget - https://docs.rs/ratatui/latest/ratatui/widgets/struct.Clear.html
- Ratatui popup example - https://github.com/ratatui/ratatui/blob/main/examples/apps/popup/src/main.rs
- Alternate screen docs - https://ratatui.rs/concepts/backends/

## Debug captures

- `./tmp/ui-before.txt` - původní stav s zombie texty
- `./tmp/final-test.txt` - po aplikaci Clear widgetů (pořád zombie)
- `./tmp/current-state.txt` - různé stavy během debugování
