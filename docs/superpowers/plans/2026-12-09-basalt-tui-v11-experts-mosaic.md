# basalt-tui v11 experts-map inverted-ember mosaic implementation plan

**Goal:** Rework the EXPERTS MAP: adaptive row coverage, relative routed
brightness, inverted ember tiles for hot experts, inline tier legend strip.
Spec v11 (50ecc4f).

**Architecture:** Changes confined to `src/ui/experts_map.rs` (row/stride math,
style construction) + theme hooks if a dark foreground on ember is needed
(reuse existing theme colors; add one `ember_fg` if absent). No data-layer
changes: experts_map payload already carries tier/routed/recent.

**Tech stack:** Rust, ratatui; existing experts_map module from v2.1/v3.

---

## File structure

- Modify `src/ui/experts_map.rs` — adaptive rows (3-8 by panel height), stride
  coverage, relative brightness quantiles, inverted ember style, legend strip.
- Modify `src/ui/theme.rs` — add `ember_fg` (dark) if the palette lacks a
  foreground for inverted tiles; keep all three palettes consistent.
- Modify `tests/render.rs` — mosaic tests (coverage, rows, shades, inversion,
  legend).

### Task 1: Adaptive coverage + stride

**Files:**
- Modify: `src/ui/experts_map.rs`, `tests/render.rs`

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn experts_map_adaptive_coverage() {
    let map = experts_fixture(10240);
    let tall = render_experts_panel(120, 10, &map); // 10 rows of panel height
    let short = render_experts_panel(120, 4, &map);
    assert!(map_rows(&tall).len() >= 5 && map_rows(&tall).len() <= 8);
    assert!(map_rows(&short).len() >= 3);
    assert!(caption_shown(&tall).contains("of 10240 shown"));
    // coverage: shown >= rows * inner (stride fills the grid)
    assert!(shown_count(&tall) >= 5 * (120 - 4));
}
```

Helpers `render_experts_panel`/`map_rows`/`caption_shown`/`shown_count` in
tests/render.rs (fixture: tier/routed/recent arrays of 10240).

- [ ] **Step 2: Run to verify fail** — Expected: FAIL (fixed 5 rows, 640 shown).
- [ ] **Step 3: Implement** — rows = clamp(panel_height − 2 caption/legend rows,
  3, 8); stride = total / (rows × inner) so the grid fills; caption
  `N of 10240 shown`.
- [ ] **Step 4: Run to verify pass** — Expected: PASS.
- [ ] **Step 5: Commit** — `feat: experts map adaptive row coverage`

### Task 2: Relative heat + inverted ember + legend

**Files:**
- Modify: `src/ui/experts_map.rs`, `src/ui/theme.rs`, `tests/render.rs`

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn experts_map_heat_and_emergency() {
    let map = experts_fixture_skewed_routed(); // one expert at window max
    let buf = render_experts_panel(120, 6, &map);
    // 4 distinct brightness shades produced across cells
    assert!(distinct_shades(&buf) >= 4);
    // hot expert (recent < 1.0) carries inverted style: bg == ember color
    let hot = cell_of(&buf, hot_idx);
    assert_eq!(hot.bg, theme().ember);
    assert_ne!(hot.fg, theme().ember); // dark glyph on ember bg
    // legend strip present at wide, absent at narrow
    assert!(render_experts_panel(120, 6, &map).iter().any(|l| l.contains("vram")
        && l.contains("ssd")));
    assert!(!render_experts_panel(50, 6, &map).iter().any(|l| l.contains("vram")));
}
```

- [ ] **Step 2: Run to verify fail** — Expected: FAIL.
- [ ] **Step 3: Implement** — brightness = quantile of routed vs current window
  max (4 shades); ember cells: bg = theme ember, fg = dark (`ember_fg`); legend
  strip `█vram █peer █ram █ssd` colored per tier when inner ≥ 60; caption
  updated. Empty map → caption-only, no panic.
- [ ] **Step 4: Run to verify pass** — Expected: PASS.
- [ ] **Step 5: Commit** — `feat: experts map relative heat, inverted ember, legend`

### Task 3: Full verification

- [ ] **Step 1:** detached `cargo test` RC=0 (all suites incl. new mosaic tests).
- [ ] **Step 2:** detached `cargo build --release` RC=0; reinstall via
  `install -m 755` to `~/.local/bin/basalt-tui`.
- [ ] **Step 3:** pty smokes via `script -qec` at 120 and 90 cols over live
  :8080 read-only: adaptive rows + legend strip + caption visible on live data
  (ember tiles appear only under load — absence at idle is fine; inversion
  covered by TestBuffer tests), zero panics, clean q.
- [ ] **Step 4:** commit any fixes; report tests/commit/deviations.

## Self-review notes

- Spec coverage: v11 items 1-6 map to tasks 1-3.
- No placeholders: helpers named; fixture builders described.
- Type consistency: rows 3-8, shades 4, legend threshold 60, ember rule
  recent < 1.0 — identical to spec.
