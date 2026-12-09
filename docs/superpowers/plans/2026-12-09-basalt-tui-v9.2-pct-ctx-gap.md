# basalt-tui v9.2 slots pct/ctx separator implementation plan

**Goal:** Put a 2-space gap between the percent band and the ctx label in the
SLOTS grid, and move the ctx-drop tier threshold to inner <56. Spec v9.2 (9b7a3c4).

**Architecture:** One constant change in `src/ui/slots.rs` column math + tier
threshold; tier test gains a gap assertion. No other panel touches.

**Tech stack:** Rust, ratatui; existing slots grid from v9.

---

## File structure

- Modify `src/ui/slots.rs` — insert 2-space separator after the pct band; ctx
  tier threshold 54 → 56 (full grid = 3+8+20+7+2+4+10 = 54 inner).
- Modify `tests/render.rs` — gap assertion in the tier test.

### Task 1: Separator + threshold

**Files:**
- Modify: `src/ui/slots.rs`, `tests/render.rs`

- [ ] **Step 1: Write the failing test** (extend `slots_narrow_tiers` /
  `slots_fixed_grid_columns`)

```rust
#[test]
fn slots_pct_ctx_gap() {
    let buf = render_slots(64, &two_slot_fixture()); // inner 62 >= 56: full grid
    let lines = rows(&buf);
    let s0 = lines.iter().find(|l| l.contains("s0")).unwrap();
    let pct_end = pct_end_col(s0);           // existing helper
    let ctx_start = col_of(s0, "ctx");       // existing helper
    assert_eq!(ctx_start - pct_end, 2, "2-space separator between pct and ctx");
}
```

- [ ] **Step 2: Run to verify fail** — Expected: FAIL (gap 0 today).
- [ ] **Step 3: Implement** — add the 2-space gap in the row-grammar constant
  math; ctx-drop threshold `inner_w < 54` → `< 56`; pct threshold unchanged.
- [ ] **Step 4: Run to verify pass** — Expected: PASS.
- [ ] **Step 5: Commit** — `feat: slots pct/ctx separator + tier threshold`

### Task 2: Full verification

- [ ] **Step 1:** detached `cargo test` RC=0 (all suites incl. updated tiers).
- [ ] **Step 2:** detached `cargo build --release` RC=0; reinstall via
  `install -m 755` to `~/.local/bin/basalt-tui`.
- [ ] **Step 3:** pty smoke via `script -qec 'stty rows 34 cols 120; …'` over
  live :8080 read-only: visible 2-space gap between pct and ctx on live slot
  rows, aligned ctx column, zero panics, clean q.
- [ ] **Step 4:** commit any fixes; report tests/commit/deviations.

## Self-review notes

- Spec coverage: v9.2 items 1-4 map to tasks 1-2.
- No placeholders: helpers (`render_slots`, `two_slot_fixture`, `pct_end_col`,
  `col_of`) exist from v9 test work.
- Type consistency: widths/thresholds identical to spec v9.2.
