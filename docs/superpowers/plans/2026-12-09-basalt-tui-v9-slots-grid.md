# basalt-tui v9 slots fixed-grid implementation plan

**Goal:** Rebuild the SLOTS panel rows on one shared fixed-column grid (bar-first,
with ctx value in its own aligned column), per spec v9.

**Architecture:** Rendering-only change in `src/ui/slots.rs`: replace the current
variable-width slot rows with constant column starts; stats line indents to the
meter start. Data, keys, panel split unchanged.

**Tech stack:** Rust, ratatui; existing bracket-bar widget.

---

## File structure

- Modify `src/ui/slots.rs` — fixed-grid row grammar + narrow tiers.
- Modify `tests/render.rs` — new grid assertions; update existing slots tests.

### Task 1: Wide grid row grammar

**Files:**
- Modify: `src/ui/slots.rs`
- Test: `tests/render.rs`

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn slots_fixed_grid_columns() {
    let buf = render_slots(58, &two_slot_fixture()); // half-panel width
    let lines = rows(&buf);
    let s0 = lines.iter().find(|l| l.contains("s0")).unwrap();
    let s1 = lines.iter().find(|l| l.contains("s1")).unwrap();
    // meter bracket starts at the same column on both rows
    assert_eq!(s0.find('[').unwrap(), s1.find('[').unwrap(), "meter start aligned");
    // pct column: right-aligned 7-wide at fixed end column
    assert_eq!(pct_end_col(s0), pct_end_col(s1));
    // ctx value right-aligned in its 10-wide band: '0/262K' and '112K/262K'
    // share the same band end column
    assert_eq!(ctx_end_col(s0), ctx_end_col(s1));
    // stats line indents to the meter start
    let st = lines.iter().find(|l| l.contains("draft")).unwrap();
    assert_eq!(st.find("draft").unwrap(), s0.find('[').unwrap());
}
```

Helpers `pct_end_col`/`ctx_end_col` in tests/render.rs if absent (first non-space
column of the trailing group, or band-end computed from the right edge of the
band).

- [ ] **Step 2: Run to verify fail** — Expected: FAIL (variable-width rows).
- [ ] **Step 3: Implement** — column plan per spec v9 item 1:
  `sN`(3) │ `state`(8) │ meter bracket fixed start width 20 │ pct 7 right-aligned │
  `ctx` label 4 │ ctx value right-aligned 10-wide band; stats line indented to
  meter start. Every column start a constant.
- [ ] **Step 4: Run to verify pass** — Expected: PASS.
- [ ] **Step 5: Commit** — `feat: slots fixed-column grid`

### Task 2: Narrow tiers

**Files:**
- Modify: `src/ui/slots.rs`
- Test: `tests/render.rs`

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn slots_narrow_tiers() {
    let buf = render_slots(40, &two_slot_fixture());
    let lines = rows(&buf);
    let s0 = lines.iter().find(|l| l.contains("s0")).unwrap();
    assert!(s0.contains('['), "meter survives narrow");
    assert!(!s0.contains("ctx"), "ctx drops first under 80 inner cols");
}
```

- [ ] **Step 2: Run to verify fail** — Expected: FAIL.
- [ ] **Step 3: Implement** — <80 inner cols per half-panel: drop ctx column
  first, then percent (bar + label + state survive); constants unchanged for the
  surviving columns.
- [ ] **Step 4: Run to verify pass** — Expected: PASS.
- [ ] **Step 5: Commit** — `feat: slots narrow-column tiers`

### Task 3: Existing tests + full verification

- [ ] **Step 1:** update existing slots render/unit tests to the new grid
  expectations (they assert old variable layout); keep coverage of state text,
  bar fill semantics.
- [ ] **Step 2:** detached `cargo test` RC=0 (all suites).
- [ ] **Step 3:** detached `cargo build --release` RC=0; reinstall via
  `install -m 755` to `~/.local/bin/basalt-tui`.
- [ ] **Step 4:** pty smoke via `script -qec 'stty rows 34 cols 120; …'` over live
  :8080 read-only: aligned meters/pct/ctx columns over live slot data, zero
  panics, clean q.
- [ ] **Step 5:** commit any fixes; report tests/commit/deviations.

## Self-review notes

- Spec coverage: v9 items 1-5 map to tasks 1-3; tiers + alignment tested.
- No placeholders: code blocks real; helper names defined inline.
- Type consistency: fixture helpers (`two_slot_fixture`, `rows`) exist from v6/v8
  test work; column widths identical to spec v9.
