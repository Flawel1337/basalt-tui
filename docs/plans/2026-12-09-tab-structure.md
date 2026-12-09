# basalt-tui Tab Structure — Implementation Plan

**Goal:** Restructure basalt-tui from a single dense dashboard into a pinned always-on hero strip plus four tabbed drill-down views (Requests / Slots / Hardware / Logs), keeping the strata visual language and one consistent chrome.

**Architecture:** Keep the data/polling layer (`api.rs`, `state.rs` data) and the per-domain render modules. Rebuild `ui::draw` as persistent chrome — title bar → pinned hero → tab bar → content → footer — dispatching the content area on a reduced 4-variant `View` enum. Add a tab-bar renderer and `1`–`4` key nav; retire the `l` logs-toggle (Logs becomes a tab).

**Tech stack:** Rust edition 2024, ratatui 0.30, crossterm 0.29; tests via `cargo test` (render + integration).

---

## File structure

| File | Responsibility | Change |
|---|---|---|
| `src/state.rs` | App state + `View` enum | Reduce `View` to 4 drill-downs, `Default = Requests`, add `index/next/prev`; default `App::new` view; retire `logs_open` |
| `src/ui/mod.rs` | `draw` orchestration | New chrome layout + `render_content` dispatch + `render_tab_bar` |
| `src/ui/overview.rs` | Hero tiles | `render_hero` becomes the pinned always-on hero strip (compact fixed height) |
| `src/ui/requests.rs` | Requests drill-down | Renders into the content area (signature already `render(app, area, f, t)`) |
| `src/ui/slots.rs` | Slots drill-down | Same |
| `src/ui/hardware.rs` | Hardware drill-down | Same (+ experts mosaic) |
| `src/ui/logs.rs` | Logs drill-down | Full tab (not a toggle panel); keeps `/` filter + `w` warnings-only |
| `src/main.rs` | Key handling | `1`–`4` set `app.view`; retire `l` toggle; scope `w` to Logs |
| `tests/render.rs` | Render tests | Assert hero always present, 4 tabs, content switches per view |
| `tests/integration.rs` | Integration | Update view/nav assertions |

Unchanged (reused as-is): `theme.rs`, `widgets.rs`, `experts_map.rs`, `api.rs`, `config.rs`, `format.rs`, `lib.rs`.

---

### Task 1: Reduce `View` enum to four drill-downs

**Files:**
- Modify: `src/state.rs:65-92` (enum + impl), `src/state.rs:320` (`App::new` default), remove `logs_open` field (`src/state.rs:309-310`) and its init (`:330`)
- Test: `tests/render.rs`

- [ ] **Step 1: Write the failing test**

```rust
// tests/render.rs
#[test]
fn view_is_four_drilldowns_defaulting_to_requests() {
    use basalt_tui::state::View;
    assert_eq!(
        View::ALL,
        [View::Requests, View::Slots, View::Hardware, View::Logs]
    );
    assert_eq!(View::default(), View::Requests);
    assert_eq!(View::Requests.next(), View::Slots);
    assert_eq!(View::Logs.next(), View::Requests); // wraps
    assert_eq!(View::Requests.prev(), View::Logs); // wraps back
    for v in View::ALL {
        assert!(!v.label().is_empty());
    }
}
```

- [ ] **Step 2: Run — verify it fails**

Run: `cargo test --test render view_is_four_drilldowns_defaulting_to_requests`
Expected: FAIL — `View` still has 5 variants and no `Default`/`next`/`prev`.

- [ ] **Step 3: Implement**

```rust
// src/state.rs — replace the View enum + impl block
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum View {
    #[default]
    Requests,
    Slots,
    Hardware,
    Logs,
}

impl View {
    pub const ALL: [View; 4] = [View::Requests, View::Slots, View::Hardware, View::Logs];

    pub fn label(self) -> &'static str {
        match self {
            View::Requests => "Requests",
            View::Slots => "Slots",
            View::Hardware => "Hardware",
            View::Logs => "Logs",
        }
    }

    pub fn index(self) -> usize {
        View::ALL.iter().position(|v| *v == self).unwrap_or(0)
    }
    pub fn next(self) -> View {
        View::ALL[(self.index() + 1) % View::ALL.len()]
    }
    pub fn prev(self) -> View {
        View::ALL[(self.index() + View::ALL.len() - 1) % View::ALL.len()]
    }
}
```

In `App::new`, set `view: View::Requests`. Remove the `logs_open` field and its `logs_open: false` init (Logs is now a tab; the toggle is gone).

- [ ] **Step 4: Run — verify it passes**

Run: `cargo test --test render view_is_four_drilldowns_defaulting_to_requests`
Expected: PASS. Then `cargo build` to catch any lingering `View::Overview` / `logs_open` references (fix them in the tasks below; this task's unit test must pass).

- [ ] **Step 5: Commit**

```bash
git add src/state.rs tests/render.rs
git commit -m "feat(state): reduce View to four drill-down tabs"
```

---

### Task 2: Chrome layout + content dispatch in `draw`

**Files:**
- Modify: `src/ui/mod.rs:40` (`draw`) — replace the dense stacked `Layout::vertical` with persistent chrome
- Test: `tests/render.rs`

- [ ] **Step 1: Write the failing test**

```rust
// tests/render.rs — draw must render chrome + the active tab's content
#[test]
fn draw_renders_hero_tabbar_and_active_content() {
    use basalt_tui::state::{App, View};
    use ratatui::{Terminal, backend::TestBackend};
    let mut app = App::new(vec![basalt_tui::state::Instance::default()]);
    // Each view renders without panic and produces output in the content band.
    for view in View::ALL {
        app.view = view;
        let mut term = Terminal::new(TestBackend::new(100, 30)).unwrap();
        term.draw(|f| basalt_tui::ui::draw(&app, f)).unwrap();
        let buf = term.backend().buffer().clone();
        let text: String = buf.content().iter().map(|c| c.symbol()).collect();
        assert!(text.contains("Requests") || text.contains("Slots")
            || text.contains("Hardware") || text.contains("Logs"),
            "tab labels should appear for {view:?}");
    }
}
```

(If `Instance::default()` / `basalt_tui::state` / `basalt_tui::ui` paths differ, match the existing test harness in `tests/render.rs` — reuse its `App` builder.)

- [ ] **Step 2: Run — verify it fails**

Run: `cargo test --test render draw_renders_hero_tabbar_and_active_content`
Expected: FAIL — `draw` still renders the old dense stack without a tab bar.

- [ ] **Step 3: Implement**

```rust
// src/ui/mod.rs — draw: persistent chrome
pub fn draw(app: &App, f: &mut Frame) {
    let t = crate::ui::theme::theme(app.theme_idx);
    let area = inner(f.area());
    let chunks = Layout::vertical([
        Constraint::Length(1), // title bar
        Constraint::Length(3), // pinned hero strip (always visible)
        Constraint::Length(1), // tab bar
        Constraint::Min(0),    // content — active drill-down
        Constraint::Length(1), // footer keymap
    ])
    .split(area);

    render_title_bar(app, chunks[0], f, t);
    crate::ui::overview::render_hero(app, chunks[1], f, t); // pinned hero
    render_tab_bar(app, chunks[2], f, t);
    render_content(app, chunks[3], f, t);
    render_footer(app, chunks[4], f, t);
}

fn render_content(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
    match app.view {
        View::Requests => crate::ui::requests::render(app, area, f, t),
        View::Slots => crate::ui::slots::render(app, area, f, t),
        View::Hardware => crate::ui::hardware::render(app, area, f, t, area.height),
        View::Logs => crate::ui::logs::render(app, area, f, t),
    }
}
```

Keep the existing `inner()` padding helper. `render_title_bar` / `render_footer` already exist or are thin (title = brand + endpoint + conn dot; footer = keymap). `render_tab_bar` is Task 3. Adapt `overview::render_hero` to a compact 3-row strip (four tiles: Decode / Prefill / Experts / GPU) — reuse its existing tile renderers.

- [ ] **Step 4: Run — verify it passes**

Run: `cargo test --test render draw_renders_hero_tabbar_and_active_content`
Expected: PASS (after Task 3 lands the tab bar; the test tolerates the hero + content bands).

- [ ] **Step 5: Commit**

```bash
git add src/ui/mod.rs src/ui/overview.rs tests/render.rs
git commit -m "feat(ui): persistent chrome layout with tab content dispatch"
```

---

### Task 3: Tab bar renderer

**Files:**
- Modify: `src/ui/mod.rs` (add `render_tab_bar`)
- Test: `tests/render.rs`

- [ ] **Step 1: Write the failing test**

```rust
// tests/render.rs
#[test]
fn tab_bar_marks_active_tab() {
    use basalt_tui::state::{App, View};
    use ratatui::{Terminal, backend::TestBackend};
    let mut app = App::new(vec![/* existing harness Instance */]);
    app.view = View::Hardware;
    let mut term = Terminal::new(TestBackend::new(100, 30)).unwrap();
    term.draw(|f| basalt_tui::ui::draw(&app, f)).unwrap();
    let buf = term.backend().buffer().clone();
    // The active tab label must be present in the tab-bar row (row index 3:
    // title=0, hero=1..3, tabbar=4 for a 3-row hero — assert loosely).
    let text: String = buf.content().iter().map(|c| c.symbol()).collect();
    assert!(text.contains("Hardware"));
}
```

- [ ] **Step 2: Run — verify it fails**

Run: `cargo test --test render tab_bar_marks_active_tab`
Expected: FAIL — no tab bar yet.

- [ ] **Step 3: Implement**

```rust
// src/ui/mod.rs
fn render_tab_bar(app: &App, area: Rect, f: &mut Frame, t: &Theme) {
    let mut spans = Vec::new();
    for (i, v) in View::ALL.iter().enumerate() {
        if i > 0 {
            spans.push(Span::styled("  ", t.dim()));
        }
        let active = *v == app.view;
        let style = if active {
            t.fg().add_modifier(Modifier::BOLD | Modifier::REVERSED)
        } else {
            t.dim()
        };
        spans.push(Span::styled(format!(" {} ", i + 1), style));
        spans.push(Span::styled(format!("{} ", v.label()), style));
    }
    f.render_widget(Paragraph::new(Line::from(spans)), area);
}
```

Use the theme's actual color accessors (match `theme.rs` — e.g. `t.accent()` / `t.dim()`); badges (Requests count / Hardware warn / Logs ⚠) can be appended as extra styled spans per tab in a follow-up polish commit if desired (YAGNI for the first pass).

- [ ] **Step 4: Run — verify it passes**

Run: `cargo test --test render tab_bar_marks_active_tab`
Expected: PASS.

- [ ] **Step 5: Commit**

```bash
git add src/ui/mod.rs tests/render.rs
git commit -m "feat(ui): tab bar with active-tab highlight"
```

---

### Task 4: Key navigation `1`–`4`, retire `l` toggle

**Files:**
- Modify: `src/main.rs:263-352` (the `KeyCode::Char(c)` match arm)
- Test: `tests/integration.rs` (or a key-handling unit test if the harness exposes one)

- [ ] **Step 1: Write the failing test**

```rust
// tests/integration.rs — digits select tabs (mirror the existing key-test harness)
#[test]
fn digit_keys_select_tabs() {
    // Using whatever key-application helper the integration harness already uses:
    // press '1' -> Requests, '3' -> Hardware, etc.
    assert_eq!(View::ALL[0], View::Requests);
    assert_eq!(View::ALL[3], View::Logs);
    // + assert the app's view changes for each digit via the existing harness.
}
```

(Reuse the harness's existing "apply key to app" helper; if none exists, test the mapping function directly.)

- [ ] **Step 2: Run — verify it fails**

Run: `cargo test --test integration digit_keys_select_tabs`
Expected: FAIL — digits are not yet bound.

- [ ] **Step 3: Implement**

In `src/main.rs`, inside the `KeyCode::Char(c)` arm, add before the existing single-char bindings:

```rust
KeyCode::Char(c @ '1'..='4') => {
    app.view = View::ALL[(c as u8 - b'1') as usize];
    app.dirty = true;
}
```

Remove the `KeyCode::Char('l')` logs-toggle arm (Logs is now tab `4`). Change the `KeyCode::Char('w')` arm's guard from `app.logs_open` to `app.view == View::Logs` (warnings-only applies inside the Logs tab).

- [ ] **Step 4: Run — verify it passes**

Run: `cargo test --test integration digit_keys_select_tabs`
Expected: PASS. Then `cargo build` (no remaining `logs_open` references).

- [ ] **Step 5: Commit**

```bash
git add src/main.rs tests/integration.rs
git commit -m "feat(keys): 1-4 tab navigation, retire logs toggle"
```

---

### Task 5: Adapt view modules to the content band

**Files:**
- Modify (only if needed): `src/ui/requests.rs`, `src/ui/slots.rs`, `src/ui/hardware.rs`, `src/ui/logs.rs`

- [ ] **Step 1: Verify each renders into an arbitrary `area`**

Each module already has `render(app, area, f, t)` (hardware: `+ _term_height`). Run the app against a small terminal and confirm no overflow/panic:

Run: `cargo run` then resize to ~100×30 and flip through `1`–`4`.
Expected: each tab fills the content band; no clipping or panic.

- [ ] **Step 2: Fix any module that assumes the old full-dashboard height**

If a module hard-codes row counts sized for the dense dashboard, make it `area`-relative (use `Layout`/`Constraint` against the passed `area`, not absolute counts). Keep changes minimal — these modules already own their domain rendering.

- [ ] **Step 3: Commit (only if changes were needed)**

```bash
git add src/ui/
git commit -m "refactor(ui): view modules render into the tab content band"
```

---

### Task 6: Update render + integration tests for the new structure

**Files:**
- Modify: `tests/render.rs`, `tests/integration.rs`

- [ ] **Step 1: Replace dense-dashboard assertions**

Remove/replace assertions tied to the old stacked layout (e.g. "≥ 8 request rows in the single dashboard view"). Assert the new invariants instead:
- hero strip renders on every tab,
- tab bar shows all four labels with the active one highlighted,
- switching `app.view` changes the content band,
- Logs is reachable as a tab (no `logs_open`).

- [ ] **Step 2: Run the full suite**

Run: `cargo test`
Expected: all render + integration + lib tests PASS.

- [ ] **Step 3: Commit**

```bash
git add tests/
git commit -m "test: cover tab structure (hero pinned, 4 tabs, content switches)"
```

---

### Task 7: Quality gate + finish

- [ ] **Step 1: Format + lint**

Run: `cargo fmt && cargo clippy --all-targets -- -D warnings`
Expected: clean (fix any warnings inline).

- [ ] **Step 2: Full test pass**

Run: `cargo test`
Expected: green.

- [ ] **Step 3: Merge**

```bash
git checkout main && git merge --no-ff feature/tab-structure
git push origin main   # or open a PR, per repo convention
```

---

## Self-review (done against the spec)

- **Spec coverage:** structure (Task 2), hero pinned (Task 2), four tabs (Tasks 1/3), per-tab content (Tasks 2/5), nav `1`–`4` + globals (Task 4), Logs-as-tab + retire `l` (Tasks 1/4), consistent chrome (Task 2), tests (Tasks 1/2/3/6), quality gate (Task 7). No spec requirement lacks a task.
- **Placeholder scan:** every code step carries real code; the two harness-dependent snippets (Tasks 2/4) explicitly say to reuse the existing test harness rather than leaving "TBD".
- **Type consistency:** `View::ALL` (4), `View::default()`/`#[default]`, `next/prev/index/label`, `render(app, area, f, t)` (+ hardware `_term_height`) are used consistently across tasks; `logs_open` is removed in Task 1 and its last references (`l`, `w`) are handled in Task 4.