# basalt-tui v10 slots fluid-meter implementation plan

**Goal:** SLOTS meter becomes fluid (inner − 27, min 10) with a fixed 16-cell
right reservation (2-gap + ctx label 4 + value band 10); percent moves into the
stats line. Spec v10 (4495281).

**Architecture:** Row-grammar constant math in `src/ui/slots.rs`: meter span
computed from available width instead of a fixed 20; right reservation constant;
stats line gains the percent item. No other panel touches.

**Tech stack:** Rust, ratatui; existing slots grid from v9/v9.2.

---

## File structure

- Modify `src/ui/slots.rs` — fluid meter span, 16-cell right reservation, pct
  relocated to stats line, tier rule (inner <37 drops ctx).
- Modify `tests/render.rs` — fluid-width + reservation + pct-in-stats tests;
  update v9 grid tests for the new row grammar.

### Task 1: Fluid meter row grammar

**Files:**
- Modify: `src/ui/slots.rs`, `tests/render.rs`

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn slots_fluid_meter_and_reservation() {
    let wide = render_slots(100, &two_slot_fixture());   // inner ~98
    let mid  = render_slots(64,  &two_slot_fixture());   // inner ~62
    let wide_row = meter_row(&wide, "s0");
    let mid_row  = meter_row(&mid, "s0");
    // meter width follows inner - 27 (min 10)
    assert_eq!(meter_width(wide_row), 98 - 27);
    assert_eq!(meter_width(mid_row), 62 - 27);
    // right reservation constant: ctx band end sits 16 from the right edge...
    assert_eq!(ctx_band_end_from_right(wide_row), 0); // band flush right minus margin
    // pct lives in the stats line, not row 1
    assert!(!wide_row.contains('%'));
    assert!(stats_row(&wide, "s0").unwrap().contains("0.0%"));
}
```

Helpers `meter_row`/`meter_width`/`ctx_band_end_from_right`/`stats_row` in
tests/render.rs (or reuse existing `buf_rows` + col_of patterns).

- [ ] **Step 2: Run to verify fail** — Expected: FAIL (fixed 20-wide meter, pct on row 1).
- [ ] **Step 3: Implement** — meter span = inner − 27 (min 10); reservation 16
  (2-gap + ctx 4 + value band 10 right-aligned); stats line: `draft X% · PCT% ·
  VRAM … · look/s N` indented to meter start; tier inner <37 drops ctx (meter =
  inner − 11, min 10).
- [ ] **Step 4: Run to verify pass** — Expected: PASS.
- [ ] **Step 5: Commit** — `feat: slots fluid meter with lean right reservation`

### Task 2: Existing tests + full verification

- [ ] **Step 1:** update v9/v9.2 grid + gap tests to the new grammar (pct gone
  from row 1; gap now between meter end and ctx label; alignment assertions kept).
- [ ] **Step 2:** detached `cargo test` RC=0 (all suites).
- [ ] **Step 3:** detached `cargo build --release` RC=0; reinstall via
  `install -m 755` to `~/.local/bin/basalt-tui`.
- [ ] **Step 4:** pty smokes via `script -qec` at 120 and 90 cols over live
  :8080 read-only: fluid meter visibly wider than v9's fixed 20, ctx band aligned,
  pct in stats line, zero panics, clean q.
- [ ] **Step 5:** commit any fixes; report tests/commit/deviations.

## Self-review notes

- Spec coverage: v10 items 1-5 map to tasks 1-2.
- No placeholders: helpers named; existing v9 helpers reused.
- Type consistency: 27 = 11 left + 16 reservation; tier 37 = 11 + 10 + 16.
