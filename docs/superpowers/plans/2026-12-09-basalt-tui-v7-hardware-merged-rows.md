# basalt-tui v7 hardware merged-rows implementation plan

**Goal:** Rebuild the HARDWARE panel as merged meter + sparkline + value rows with a
fixed value column and tight units, per spec v7.

**Architecture:** Rendering-only changes in existing modules: `format.rs` owns the
tight unit strings, `ui/hardware.rs` owns the merged-row grammar, `ui/mod.rs`
adjusts the hardware zone budget so freed rows flow to the requests filler. Data
flow, keys and other panels unchanged.

**Tech stack:** Rust, ratatui; existing theme/widget layer (segment_meter, ramp
sparklines, palette keys temp/power/mem).

---

## File structure

- Modify `src/format.rs` — tight unit formatters (temp/power/mem); percent unchanged.
- Modify `src/ui/hardware.rs` — merged-row renderer (label │ meter │ spark │ value
  column), fixed value-column start, conditional PCIe row; separate history section
  and blank-row spacing removed.
- Modify `src/ui/mod.rs` — hardware zone budget ~8 rows (title + 4 gauges +
  conditional PCIe); v6 filler rule keeps priority for leftover rows.
- Modify `tests/render.rs` — new assertions (value-column start both width modes,
  tight unit strings, spark presence/absence, zone budget).

### Task 1: Tight unit formatters

**Files:**
- Modify: `src/format.rs`
- Test: `src/format.rs` (module tests)

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn units_are_tight() {
    assert_eq!(temp(44.0), "44°C");
    assert_eq!(power(26.0, 360.0), "26 / 360W");
    assert_eq!(mem(14.8, 15.9), "14.8 / 15.9GiB");
    assert_eq!(percent(2.4), "2%");
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test units_are_tight` (detached, RC log)
Expected: FAIL — old spaced forms ("44 °C", "26 / 360 W", "14.8 / 15.9 GiB").

- [ ] **Step 3: Write the minimal implementation**

```rust
pub fn temp(v: f32) -> String { format!("{}°C", v.round() as i32) }
pub fn power(cur: f32, limit: f32) -> String { format!("{:.0} / {:.0}W", cur, limit) }
pub fn mem(used: f32, total: f32) -> String { format!("{:.1} / {:.1}GiB", used, total) }
pub fn percent(v: f32) -> String { format!("{:.0}%", v) }
```

- [ ] **Step 4: Run tests to verify they pass**

Run: `cargo test units_are_tight` — Expected: PASS.

- [ ] **Step 5: Commit**

`git commit -m "feat: tight unit formatters (no space value-unit)"`

### Task 2: Merged hardware rows

**Files:**
- Modify: `src/ui/hardware.rs`
- Test: `tests/render.rs`

- [ ] **Step 1: Write the failing tests**

Helpers (define in `tests/render.rs` if absent): `value_column_start(line)` returns
the column of the first value char after the spark; `has_ramp(line)` true when the
line contains ≥3 consecutive ramp chars (▁▂▃▄▅▆▇█).

```rust
#[test]
fn hardware_merged_rows_fixed_value_column() {
    let buf = render_hardware(120, 8, &hw_fixture());
    let lines = rows(&buf);
    for label in ["GPU0", "VRAM", "CPU", "RAM"] {
        let row = lines.iter().find(|l| l.contains(label)).unwrap();
        assert!(row.contains('▰') && row.contains('▱'), "{label} cube meter");
        assert!(has_ramp(row), "{label} inline sparkline");
        assert_eq!(value_column_start(row), 34, "{label} value column");
    }
}

#[test]
fn hardware_narrow_drops_spark() {
    let buf = render_hardware(90, 8, &hw_fixture());
    let row = rows(&buf).iter().find(|l| l.contains("GPU0")).unwrap();
    assert!(!has_ramp(row), "sparkline drops below 100 cols");
    assert_eq!(value_column_start(row), 24);
}
```

- [ ] **Step 2: Run tests to verify they fail**

Run: `cargo test hardware_merged` / `hardware_narrow` — Expected: FAIL (old v6
layout: separate history rows, spaced units, no fixed column).

- [ ] **Step 3: Write the minimal implementation**

Row grammar: `LABEL(6) │ cube meter(14) │ [spark(10) if wide] │ value column`.
Wide = inner ≥ 100: value column starts col 34; narrow: spark dropped, value
column starts col 24. GPU0 value group = percent + temp + power; VRAM/RAM = mem
pair; CPU = percent. Sparkline scales to recent-window max, no max label. Remove
v5/v6 blank-row spacing and the separate history section; keep conditional PCIe
row.

```rust
fn hardware_row(label: &str, meter_pct: f32, spark: Option<&[f32]>, values: &str,
                wide: bool) -> Line {
    let mut s = format!("{:<6}", label);
    s.push_str(&segment_meter(meter_pct, 14));
    if wide { if let Some(sp) = spark { s.push_str(&format!(" {:<10}", spark_ramp(sp, 10))); } }
    let target = if wide { 34 } else { 24 };
    while s.chars().count() < target { s.push(' '); }
    s.push_str(values);
    Line::from(s)
}
```

- [ ] **Step 4: Run tests to verify they pass**

Run: the two tests above — Expected: PASS.

- [ ] **Step 5: Commit**

`git commit -m "feat: hardware merged rows with fixed value column"`

### Task 3: Hardware zone budget + filler interaction

**Files:**
- Modify: `src/ui/mod.rs`
- Test: `tests/render.rs`

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn hardware_zone_shrinks_and_filler_keeps_priority() {
    let buf = render_dashboard(120, 34, &live_fixture());
    let (hw_rows, req_rows) = zone_heights(&buf); // from zone split helper
    assert!(hw_rows <= 8, "hardware zone ~8 rows, got {hw_rows}");
    assert!(req_rows >= 8, "requests filler keeps >=8 rows, got {req_rows}");
}
```

- [ ] **Step 2: Run to verify fail** — Expected: FAIL (v6 Min(16) hardware zone).

- [ ] **Step 3: Implement** — set hardware zone Min to 8 (title + 4 gauges + PCIe
  headroom); keep v6 rule: leftovers flow to RECENT REQUESTS first, then experts
  map grid; tight terminals squeeze SLOTS|HARDWARE then LOGS as in v6.

- [ ] **Step 4: Run to verify pass** — Expected: PASS.

- [ ] **Step 5: Commit**

`git commit -m "feat: hardware zone budget for merged rows"`

### Task 4: Tight units everywhere + full verification

**Files:**
- Modify: `src/ui/overview.rs` (hero tile) if not already via formatters
- Test: `tests/render.rs`

- [ ] **Step 1: Write the failing test** — hero GPU tile row contains `°C` without
  a preceding space and `W` tight (e.g. contains "44°C" and "26 / 360W" pattern).
- [ ] **Step 2: Run to verify fail** (hero still spaced) — fix via formatters.
- [ ] **Step 3: Implement** — hero/compact tiles call `format::temp/power/mem`.
- [ ] **Step 4: Full verification** — detached `cargo test` RC=0 (all suites),
  `cargo build --release` RC=0, reinstall to `~/.local/bin/basalt-tui`, pty smoke
  (`script -qec 'stty rows 34 cols 120; …'`) over live :8080 read-only, ≥2 themes
  via `t`, zero panics, clean `q`.
- [ ] **Step 5: Commit** any final fixes; report tests/commit.

## Self-review notes

- Spec coverage: v7 items 1-7 each map to a task (1 units, 2 rows/column, 3 budget,
  4 propagation+verification); tests cover both width modes.
- No placeholders: every code step has real code; helper names defined inline.
- Type consistency: `temp/power/mem/percent` signatures fixed in Task 1 and reused
  in Tasks 2-4; `segment_meter`/`spark_ramp` exist from v3/v5.
