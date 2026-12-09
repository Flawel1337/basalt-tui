# basalt-tui v12 selective-ember implementation plan

**Goal:** Calm the experts map: ember tiles only for top-decile routed AND
recent < 1s; dim per-tier field with subtle shade steps; self-explaining caption
with live grid dimensions. Spec v12 (09b30a3).

**Architecture:** Style/selection logic in `src/ui/experts_map.rs` only (decile
threshold computed per poll from the routed array); caption string rebuilt with
grid dims. No data-layer or layout-budget changes beyond what v11 established.

**Tech stack:** Rust, ratatui; existing experts_map module (v11).

---

## File structure

- Modify `src/ui/experts_map.rs` — ember selection rule, dim field shades,
  caption with `R×C grid`.
- Modify `tests/render.rs` — selectivity/shades/caption tests.

### Task 1: Selective ember + calm field

**Files:**
- Modify: `src/ui/experts_map.rs`, `tests/render.rs`

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn experts_map_selective_ember() {
    let map = experts_fixture_with_decile_routed(); // 10% high routed, rest low
    let buf = render_experts_panel(120, 6, &map);
    // only top-decile + recent<1s cells carry inverted style
    let inverted = inverted_cells(&buf);
    assert!(inverted.len() <= shown_count(&buf) / 10 + 2);
    // non-hot cells: dim tier hue, no background fill
    let dim = dim_cells(&buf);
    assert!(dim.len() >= shown_count(&buf) - inverted.len());
    assert!(dim.iter().all(|c| c.bg.is_default()));
    // 2-3 shade steps exist among dim cells
    assert!(distinct_dim_shades(&buf) >= 2);
}
```

Helpers `inverted_cells`/`dim_cells`/`distinct_dim_shades` in tests/render.rs.

- [ ] **Step 2: Run to verify fail** — Expected: FAIL (v11 inverts on recent only).
- [ ] **Step 3: Implement** — ember = `recent < 1.0 && routed >= p90(routed of
  current sample)`; others dim single muted tier shade with 2-3 shade steps by
  routed quantile within dim range; no bg fills on dim cells.
- [ ] **Step 4: Run to verify pass** — Expected: PASS.
- [ ] **Step 5: Commit** — `feat: selective ember tiles + dim field shades`

### Task 2: Self-explaining caption

**Files:**
- Modify: `src/ui/experts_map.rs`, `tests/render.rs`

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn experts_map_caption_grid_dims() {
    let map = experts_fixture(10240);
    let cap = caption_of(&render_experts_panel(120, 6, &map));
    assert!(cap.contains("experts sampled"));
    assert!(cap.contains("grid"));          // R×C present
    assert!(cap.contains("hot"));
    // N == rows × inner
    assert_eq!(shown_from_caption(&cap), rows_of(&render_experts_panel(120, 6, &map)) * inner_of(120));
}
```

- [ ] **Step 2: Run to verify fail** — Expected: FAIL (old caption wording).
- [ ] **Step 3: Implement** — caption `N of TOTAL experts sampled · R×C grid ·
  [tile] = hot (<1s, top decile) · shades = routed`; legend strip unchanged
  (≥60 inner), caption-carried legend below; empty map → caption-only.
- [ ] **Step 4: Run to verify pass** — Expected: PASS.
- [ ] **Step 5: Commit** — `feat: self-explaining experts caption`

### Task 3: Full verification

- [ ] **Step 1:** detached `cargo test` RC=0 (all suites incl. new tests).
- [ ] **Step 2:** detached `cargo build --release` RC=0; reinstall via
  `install -m 755` to `~/.local/bin/basalt-tui`.
- [ ] **Step 3:** pty smokes via `script -qec` at 120 and 90 cols over live
  :8080 read-only: dim field + sparse ember (idle may show few/zero inverted
  tiles — that is the point), caption with grid dims visible, legend strip,
  zero panics, clean q.
- [ ] **Step 4:** commit any fixes; report tests/commit/deviations.

## Self-review notes

- Spec coverage: v12 items 1-5 map to tasks 1-3.
- No placeholders: helpers named; fixture builders described.
- Type consistency: decile rule, 2-3 shades, caption fragments identical to spec.
