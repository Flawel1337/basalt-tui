# basalt-tui v13 dark-field + dot-legend implementation plan

**Goal:** Experts map renders as a dark grid (default panel bg) with dim
tier-hue glyph foregrounds; sparse inverted ember tiles unchanged; legend uses
dot markers + text names instead of block swatches. Spec v13 (86558a5 + dot
amendment).

**Architecture:** Style selection in `src/ui/experts_map.rs` only (field cell
styles + legend span construction). No layout-budget or data-layer changes.

**Tech stack:** Rust, ratatui; existing experts_map module (v12).

---

## File structure

- Modify `src/ui/experts_map.rs` — default-bg field cells with dim tier fg
  shades; dot-marker legend spans.
- Modify `tests/render.rs` — field-bg/legend assertions.

### Task 1: Dark field cell styles

**Files:**
- Modify: `src/ui/experts_map.rs`, `tests/render.rs`

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn experts_map_dark_field() {
    let buf = render_experts_panel(120, 7, &experts_fixture(10240));
    let field = field_cells(&buf); // non-ember map cells
    assert!(field.iter().all(|c| c.bg == Color::Reset || c.bg.is_default()));
    // dim tier-hue foregrounds with >=2 distinct shades present
    assert!(distinct_fg_shades(&field) >= 2);
    // ember gate unchanged: inverted cells keep ember bg + dark fg
    let ember = inverted_cells(&buf);
    assert!(ember.iter().all(|c| c.bg != Color::Reset));
}
```

- [ ] **Step 2: Run to verify fail** — Expected: FAIL (v12 painted bg band).
- [ ] **Step 3: Implement** — field cells: bg default, fg = dim tier hue shade
  [0.30/0.45/0.60] by routed tercile; ember tiles keep ember bg + dark fg.
- [ ] **Step 4: Run to verify pass** — Expected: PASS.
- [ ] **Step 5: Commit** — `feat: experts map dark field with dim tier glyphs`

### Task 2: Dot-marker legend

**Files:**
- Modify: `src/ui/experts_map.rs`, `tests/render.rs`

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn experts_map_dot_legend() {
    let wide = render_experts_panel(120, 7, &experts_fixture(10240));
    let legend = legend_line(&wide);
    assert!(legend.contains("• vram") && legend.contains("• ssd"));
    assert!(!legend.contains('█'), "no block glyphs in legend");
    let narrow = render_experts_panel(50, 7, &experts_fixture(10240));
    assert!(!legend_line(&narrow).contains('• vram'), "narrow folds into caption");
}
```

- [ ] **Step 2: Run to verify fail** — Expected: FAIL (block swatches).
- [ ] **Step 3: Implement** — legend spans: `• <name>` per tier, dot in dim tier
  hue, name in text hue; inline at inner ≥ 60, caption-folded below.
- [ ] **Step 4: Run to verify pass** — Expected: PASS.
- [ ] **Step 5: Commit** — `feat: experts map dot-marker legend`

### Task 1b: Bigger glyphs + contiguous rows (owner add-on)

- Field glyphs: FILLED hexagon ⬢ in dim tier hue (idle cells); ember tiles keep
  ⬢ on ember bg. Grid rows contiguous: no blank spacer rows between map rows.
- Test: `experts_map_glyph_size_rows` — field cells carry '⬢' symbol; no blank
  row between any two adjacent grid rows (consecutive non-empty glyph rows);
  coverage cap 3-8 unchanged.
- Commit: `feat: filled-hex glyphs + contiguous map rows`

### Task 3: Full verification

- [ ] **Step 1:** detached `cargo test` RC=0 (all suites incl. new tests).
- [ ] **Step 2:** detached `cargo build --release` RC=0; reinstall via
  `install -m 755` to `~/.local/bin/basalt-tui`.
- [ ] **Step 3:** pty smokes via `script -qec` at 120 and 90 cols over live
  :8080 read-only: dark field (default bg) with dim glyph fg, dot legend inline
  at 120 / caption-folded at 90, sparse ember only under load, caption grid
  dims, zero panics, clean q.
- [ ] **Step 4:** commit any fixes; report tests/commit/deviations.

## Self-review notes

- Spec coverage: v13 items 1-4 map to tasks 1-3.
- No placeholders: helpers named; assertions match spec widths/thresholds.
- Type consistency: shades [0.30,0.45,0.60], legend threshold 60, ember gate
  unchanged — identical to spec.
