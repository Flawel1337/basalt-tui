# basalt-tui v14 — experts map warm tint  Implementation Plan

**Goal:** Replace the solid ember-background "hot tile" slabs in the EXPERTS MAP with a subtle derived warm tint (ember blended 30% toward the theme bg + full-ember glyph), and brighten the legend dot markers to full tier hues — calm field, hot gate and layout stay as v13.

**Architecture:** Pure rendering changes inside `src/ui/experts_map.rs` (one new pub blend helper, one style branch, one legend span color) plus a theme cleanup in `src/ui/theme.rs` (drop the now-unused `ember_fg` field). All behavior stays covered by the existing `tests/render.rs` integration suite; no data-flow or config changes.

**Tech stack:** Rust + ratatui (TestBackend buffer assertions), cargo test.

Spec: `docs/superpowers/specs/2026-12-09-basalt-tui-design.md` § "v14 — experts map warm tint".

---

## File map

- Modify: `src/ui/experts_map.rs` — add `pub fn tint_of` blend helper; hot-tile branch → `bg(tint_of(t.bg, t.ember, 0.30)) + fg(t.ember)`; legend dot → full tier hue; sync module doc header.
- Modify: `src/ui/theme.rs` — remove `ember_fg` field from `Theme` struct + all 3 palettes; drop its doc-comment lines.
- Modify: `tests/render.rs` — new `experts_map_tint_of_blend` + `experts_map_v14_warm_tint_hot_tiles`; update the ember assertions in `experts_map_v11_heat_emergency_legend` and `experts_map_dark_field`; update the dot assertion in `experts_map_dot_legend`.

Context the executor needs (current code, verbatim anchors):

- `experts_map.rs` hot branch (inside `render`, ~line 253):
  ```rust
  let hot = recent < 1.0 && routed >= decile;
  let style = if hot {
      // Inverted ember tile — ember bg, dark fg glyph.
      Style::new().bg(t.ember).fg(t.ember_fg)
  } else {
      // Calm field: dim single muted shade per tier, 3 subtle
      // routed-quantile steps within the dim range, no bg.
      Style::new().fg(shade(tier_base(t, tier), routed_step(routed, &sorted)))
  };
  ```
- `tier_legend_spans` dot span (~line 130):
  ```rust
  spans.push(Span::styled("• ", Style::new().fg(shade(base, 1))));
  ```
  where `base` is the `(u8, u8, u8)` tier RGB from `tier_base`.
- `theme.rs` has `pub ember_fg: Color` in the struct (~line 22, doc lines 20-22) and one `ember_fg: Color::Rgb(...)` line per palette (strata `0x201408`, btop `0x1c1108`, amber `0x221506`).
- `experts_map` is already `pub mod` in `src/ui/mod.rs` → integration tests can call `basalt_tui::ui::experts_map::tint_of`.
- Test helpers already in `tests/render.rs`: `experts_fixture(n, total)`, `experts_fixture_skewed_routed()` (routed = 100.0 for i==0 else i%32 → renders hot tiles), `render_experts_panel(w, h, &app)`, `ember_cell_styles(&buf)` → `Vec<(fg, bg)>` tuples.

---

### Task 1: `tint_of` blend helper

**Files:**
- Modify: `src/ui/experts_map.rs` (add helper near `shade`)
- Test: `tests/render.rs` (append new test)

- [ ] **Step 1: Write the failing test**

Append to `tests/render.rs`:

```rust
/// v14 task 1: per-channel tint blend — tint = base + (accent - base) * amount.
#[test]
fn experts_map_tint_of_blend() {
    use ratatui::style::Color;
    use basalt_tui::ui::experts_map::tint_of;
    // 30% toward accent, per channel rounded.
    let tint = tint_of(Color::Rgb(0, 0, 0), Color::Rgb(100, 200, 50), 0.30);
    assert_eq!(tint, Color::Rgb(30, 60, 15));
    // amount 0.0 == base; amount 1.0 == accent.
    assert_eq!(
        tint_of(Color::Rgb(10, 20, 30), Color::Rgb(200, 100, 50), 0.0),
        Color::Rgb(10, 20, 30)
    );
    assert_eq!(
        tint_of(Color::Rgb(10, 20, 30), Color::Rgb(200, 100, 50), 1.0),
        Color::Rgb(200, 100, 50)
    );
    // Rounding: 0.5 rounds up per channel.
    assert_eq!(
        tint_of(Color::Rgb(0, 0, 0), Color::Rgb(1, 1, 1), 0.5),
        Color::Rgb(1, 1, 1) // 0.5 -> 1 (round half away handled by .round())
    );
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test experts_map_tint_of_blend 2>&1 | tail -5` (redirect full output to /tmp if noisy)
Expected: FAIL — `cannot find function tint_of` / not found in module.

- [ ] **Step 3: Write the implementation**

In `src/ui/experts_map.rs`, add directly below the existing `fn shade(...)`:

```rust
/// v14: per-channel tint blend — `tint = base + (accent − base) × amount`
/// (rounded per channel); non-Rgb colors fall back to their gray
/// equivalent. Used for the warm-tint hot-tile background so every
/// palette derives its tint from the existing `ember` + `bg` fields.
pub fn tint_of(base: Color, accent: Color, amount: f64) -> Color {
    let gray = |c: Color| match c {
        Color::Rgb(r, g, b) => (r, g, b),
        _ => (0x80, 0x80, 0x80),
    };
    let (b0, b1, b2) = gray(base);
    let (a0, a1, a2) = gray(accent);
    let mix = |b: u8, a: u8| ((b as f64 + (a as f64 - b as f64) * amount).round() as u8);
    Color::Rgb(mix(b0, a0), mix(b1, a1), mix(b2, a2))
}
```

- [ ] **Step 4: Run test to verify it passes**

Run: `cargo test experts_map_tint_of_blend 2>&1 | tail -5`
Expected: PASS (1 test).

- [ ] **Step 5: Commit**

```bash
git add src/ui/experts_map.rs tests/render.rs
git commit -m "feat: v14 tint_of blend helper for warm-tint tiles"
```

---

### Task 2: Warm-tint hot tiles

**Files:**
- Modify: `src/ui/experts_map.rs` (hot branch ~line 253 + module doc header)
- Test: `tests/render.rs` (new test + update 2 existing ember assertions)

- [ ] **Step 1: Write the failing test**

Append to `tests/render.rs`:

```rust
/// v14: hot tiles render a dimmed warm tint background (ember blended
/// 30% toward theme bg) with the FULL bright ember glyph — no solid
/// ember slab.
#[test]
fn experts_map_v14_warm_tint_hot_tiles() {
    let app = experts_fixture_skewed_routed();
    let t = basalt_tui::ui::theme::theme(app.theme_idx);
    let buf = render_experts_panel(120, 12, &app);
    let expected_bg = basalt_tui::ui::experts_map::tint_of(t.bg, t.ember, 0.30);
    let ember_styles = ember_cell_styles(&buf);
    assert!(!ember_styles.is_empty(), "no hot tiles rendered");
    for (fg, bg) in &ember_styles {
        assert_eq!(*bg, expected_bg, "hot tile bg != warm tint");
        assert_eq!(*fg, t.ember, "hot tile fg != full ember");
        assert_ne!(*fg, *bg, "hot tile not inverted (fg == bg)");
    }
}
```

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test experts_map_v14_warm_tint 2>&1 | tail -8`
Expected: FAIL — hot tile bg is `t.ember`, not the tint.

- [ ] **Step 3: Write the implementation**

In `src/ui/experts_map.rs`, replace the hot branch:

```rust
                let style = if hot {
                    // v14: warm tint — dimmed ember (30% toward theme bg)
                    // as the tile background, FULL bright ember glyph on
                    // top. No solid ember slab.
                    Style::new().bg(tint_of(t.bg, t.ember, 0.30)).fg(t.ember)
                } else {
```

(else-branch unchanged.) Update the module doc header: replace the v12 bullet line "`ember_fg` foreground hex glyph) ONLY when..." with a v14 line:

```
//! v14 warm tint: hot tiles (recent < 1.0s AND routed top decile) paint
//! a dimmed warm-tint background (ember blended 30% toward theme bg via
//! `tint_of`) with the FULL bright ember hex glyph — subtle fill, no
//! solid orange slab.
```

In `tests/render.rs`, update the two existing ember assertions (they still expect the old slab):

1. `experts_map_v11_heat_emergency_legend` (~line 1234): replace
   ```rust
    // Inverted ember tiles: bg = ember, fg = ember_fg (dark), inverted.
    let ember_styles = ember_cell_styles(&buf);
    assert!(!ember_styles.is_empty(), "no ember tiles rendered");
    for (fg, bg) in &ember_styles {
        assert_eq!(*bg, t.ember, "ember tile bg != ember");
        assert_eq!(*fg, t.ember_fg, "ember tile fg != ember_fg");
        assert_ne!(*fg, *bg, "ember tile not inverted (fg == bg)");
    }
   ```
   with
   ```rust
    // v14 warm-tint tiles: bg = tint_of(bg, ember, 0.30), fg = full ember.
    let ember_styles = ember_cell_styles(&buf);
    assert!(!ember_styles.is_empty(), "no ember tiles rendered");
    let tint = basalt_tui::ui::experts_map::tint_of(t.bg, t.ember, 0.30);
    for (fg, bg) in &ember_styles {
        assert_eq!(*bg, tint, "ember tile bg != warm tint");
        assert_eq!(*fg, t.ember, "ember tile fg != full ember");
        assert_ne!(*fg, *bg, "ember tile not inverted (fg == bg)");
    }
   ```
2. `experts_map_dark_field` (~line 1458): replace
   ```rust
    // Ember gate unchanged: inverted tiles keep ember bg + dark fg.
    let t = basalt_tui::ui::theme::theme(app.theme_idx);
    let ember = ember_cell_styles(&buf);
    assert!(!ember.is_empty(), "ember tiles missing");
    for (fg, bg) in &ember {
        assert_eq!(*bg, t.ember, "ember tile bg != ember");
        assert_eq!(*fg, t.ember_fg, "ember tile fg != ember_fg");
    }
   ```
   with
   ```rust
    // v14: hot tiles carry the warm tint bg + full ember fg.
    let t = basalt_tui::ui::theme::theme(app.theme_idx);
    let ember = ember_cell_styles(&buf);
    assert!(!ember.is_empty(), "ember tiles missing");
    let tint = basalt_tui::ui::experts_map::tint_of(t.bg, t.ember, 0.30);
    for (fg, bg) in &ember {
        assert_eq!(*bg, tint, "ember tile bg != warm tint");
        assert_eq!(*fg, t.ember, "ember tile fg != full ember");
    }
   ```

- [ ] **Step 4: Run full suite to verify it passes**

Run: `cargo test 2>&1 | tail -5`
Expected: PASS, 0 failures (existing 86 + new 2).

- [ ] **Step 5: Commit**

```bash
git add src/ui/experts_map.rs tests/render.rs
git commit -m "feat: v14 warm-tint hot tiles (dim ember bg + full ember glyph)"
```

---

### Task 3: Remove unused `ember_fg` theme field

**Files:**
- Modify: `src/ui/theme.rs`

- [ ] **Step 1: Verify no references remain**

Run: `grep -rn "ember_fg" src/ tests/`
Expected: only `src/ui/theme.rs` hits (struct field + doc + 3 palette lines). If any hit remains outside theme.rs, fix it before proceeding.

- [ ] **Step 2: Remove the field**

In `src/ui/theme.rs`: delete the doc-comment lines for `ember_fg` ("v11 experts-map inverted-ember tile: dark foreground on the ember bg"), the `pub ember_fg: Color,` field, and the three `ember_fg: Color::Rgb(...)` palette lines (strata `0x20, 0x14, 0x08`, btop `0x1c, 0x11, 0x08`, amber `0x22, 0x15, 0x06`). Keep `ember` (now used for both tint derivation and the hot glyph fg).

- [ ] **Step 3: Run full suite**

Run: `cargo test 2>&1 | tail -5`
Expected: PASS, no warnings about unused fields.

- [ ] **Step 4: Commit**

```bash
git add src/ui/theme.rs
git commit -m "refactor: drop unused ember_fg theme field (v14 warm tint)"
```

---

### Task 4: Brighter legend dots (full tier hue)

**Files:**
- Modify: `src/ui/experts_map.rs` (`tier_legend_spans`)
- Test: `tests/render.rs` (`experts_map_dot_legend`)

- [ ] **Step 1: Update the test first (make it fail)**

In `tests/render.rs` `experts_map_dot_legend`, replace the dim-hue dot assertion block:

```rust
    // Dots carry dim tier hues (strictly darker than the full tier color).
    let hues = [t.good, t.accent2, t.warn, t.panel];
    let row = &wide.content()[120 as usize..2 * 120 as usize];
    let dots: Vec<_> = row
        .iter()
        .filter(|c| c.symbol() == "\u{2022}")
        .map(|c| c.fg)
        .collect();
    assert_eq!(dots.len(), 4, "expected 4 legend dots, got {}", dots.len());
    for (dot, hue) in dots.iter().zip(hues) {
        let (ratatui::style::Color::Rgb(d0, d1, d2), ratatui::style::Color::Rgb(h0, h1, h2)) =
            ( *dot, hue )
        else {
            panic!("legend dot/hue must be Rgb, got {dot:?} vs {hue:?}")
        };
        assert!(
            d0 <= h0 && d1 <= h1 && d2 <= h2 && (d0 < h0 || d1 < h1 || d2 < h2),
            "legend dot not a dim tier hue: {dot:?} vs {hue:?}"
        );
    }
```

with:

```rust
    // v14: dots carry the FULL tier hue (brighter, still just • markers).
    let hues = [t.good, t.accent2, t.warn, t.panel];
    let row = &wide.content()[120 as usize..2 * 120 as usize];
    let dots: Vec<_> = row
        .iter()
        .filter(|c| c.symbol() == "\u{2022}")
        .map(|c| c.fg)
        .collect();
    assert_eq!(dots.len(), 4, "expected 4 legend dots, got {}", dots.len());
    for (dot, hue) in dots.iter().zip(hues) {
        assert_eq!(*dot, *hue, "legend dot not the full tier hue: {dot:?} vs {hue:?}");
    }
```

Also update the test doc comment: "dot in dim tier hue" → "dot in FULL tier hue (v14)".

- [ ] **Step 2: Run test to verify it fails**

Run: `cargo test experts_map_dot_legend 2>&1 | tail -8`
Expected: FAIL — dots are still `shade(base, 1)` (0.45 multiplier), not the full hue.

- [ ] **Step 3: Write the implementation**

In `src/ui/experts_map.rs` `tier_legend_spans`, replace:

```rust
        spans.push(Span::styled("• ", Style::new().fg(shade(base, 1))));
```

with:

```rust
        // v14: brighter legend dots — full tier hue (not the 0.45 dim shade).
        spans.push(Span::styled("• ", Style::new().fg(Color::Rgb(base.0, base.1, base.2))));
```

Update the `tier_legend_spans` doc comment ("dot in the dim tier hue" → "dot in the full tier hue"). The inline-strip/caption-fold logic is unchanged.

- [ ] **Step 4: Run full suite**

Run: `cargo test 2>&1 | tail -5`
Expected: PASS, 0 failures.

- [ ] **Step 5: Commit**

```bash
git add src/ui/experts_map.rs tests/render.rs
git commit -m "feat: v14 brighter legend dots (full tier hue)"
```

---

### Task 5: Palette smokes + docs sync

**Files:**
- Modify: `src/ui/experts_map.rs` (module doc header — add v14 bullet summarizing the whole change)
- No test changes.

- [ ] **Step 1: Smoke all three palettes**

The node has NO pty session — smoke via the established wrapper. For each theme index (strata/btop/amber, cycle with `t`):

```bash
script -qec "stty rows 30 cols 120; exec ~/.local/bin/basalt-tui" /dev/null
```

(If the live basalt server on :8080 is down, the TUI still renders panels with empty/zero data — sufficient to eyeball tile tints and legend dots; note this in the report.) Verify in each palette: hot tiles show a dark warm-brown patch with a bright ember hex (strata ≈ `#5B3D36` / `#f38c5a`), no solid orange slabs; legend dots are clearly colored per tier.

- [ ] **Step 2: Sync module doc + commit**

Add to the `experts_map.rs` module doc header a final v14 bullet:

```
//! v14 (warm tint): hot tiles = tint_of(bg, ember, 0.30) background +
//! full-ember glyph (no solid slab); legend dots in full tier hues.
```

```bash
git add src/ui/experts_map.rs
git commit -m "docs: v14 module header sync (warm tint)"
```

- [ ] **Step 3: Final verification**

Run: `cargo test 2>&1 | tail -3` — all green.
Run: `git log --oneline -6` — expect the 5 v14 commits on top of `5e94382` (spec).
Confirm `git status` clean.

---

## Out of scope (v14)

- Hot-gate tightening (e.g. top decile → top 5%) — possible follow-up, owner deferred.
- Calm-field shades, grid geometry, caption format, glyph modes — unchanged from v13.
