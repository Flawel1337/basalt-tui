# basalt-tui v8 requests-table width usage implementation plan

**Goal:** Rebuild the RECENT REQUESTS table so numeric columns are left-aligned at
a fixed column and extra per-request info (prompt, cache, TTFT, hit%) fills the
width, per spec v8.

**Architecture:** Extend `RequestInfo` + its /metrics parsing, then rework the
table renderer in `src/ui/requests.rs` around width tiers; formatting helpers in
`src/format.rs`. Panel layout/keys/filler rules untouched.

**Tech stack:** Rust, ratatui; existing table/widget layer.

---

## File structure

- Modify `src/state.rs` — RequestInfo gains prompt_tokens, reused, ttft_s,
  hit_rate (+ finish stored, undisplayed).
- Modify `src/api.rs` — parse the four new fields from /metrics request entries.
- Modify `src/format.rs` — K-notation, TTFT and HIT% formatters.
- Modify `src/ui/requests.rs` — tiered column plan, left-aligned fixed numeric
  start, ENDPOINT cap with `…`.
- Modify `tests/integration.rs`, `tests/render.rs` — new tests.

### Task 1: RequestInfo fields + parsing

**Files:**
- Modify: `src/state.rs`, `src/api.rs`
- Test: `tests/integration.rs`

- [ ] **Step 1: Write the failing test**

```rust
#[test]
fn request_info_parses_new_fields() {
    let ri = request_info_from_json(json!({
        "id": "r_1", "path": "/v1/chat/completions", "slot": 1, "time": 1.0,
        "duration_s": 2.0, "output_tokens": 376, "decode_tok_s": 222.1,
        "prompt_tokens": 117898, "reused": 117608, "ttft_s": 0.34,
        "hit_rate": 0.889, "finish": "stop"
    }));
    assert_eq!(ri.prompt_tokens, Some(117898));
    assert_eq!(ri.reused, Some(117608));
    assert_eq!(ri.ttft_s, Some(0.34));
    assert_eq!(ri.hit_rate, Some(0.889));
}
```

- [ ] **Step 2: Run to verify fail** — Expected: FAIL (fields missing).
- [ ] **Step 3: Implement** — add the four Option fields (+ `finish: Option<String>`
  stored, undisplayed) to RequestInfo; parse with serde defaults (missing → None).
- [ ] **Step 4: Run to verify pass** — Expected: PASS.
- [ ] **Step 5: Commit** — `feat: request info prompt/cache/ttft/hit fields`

### Task 2: Formatters

**Files:**
- Modify: `src/format.rs`
- Test: `src/format.rs` module tests

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn k_notation_and_ttft_hit() {
    assert_eq!(k_tokens(117898), "117.9K");
    assert_eq!(k_tokens(980), "980");
    assert_eq!(ttft(0.34), "0.34s");
    assert_eq!(hit_pct(0.889), "89%");
    assert_eq!(dash_or("–"), "–"); // missing-value helper identity
}
```

- [ ] **Step 2: Run to verify fail** — Expected: FAIL.
- [ ] **Step 3: Implement** — `k_tokens` (≥1000 → `{:.1}K`, else plain), `ttft`
  (`{:.2}s`), `hit_pct` (`{:.0}%`); missing values render `–` at callers.
- [ ] **Step 4: Run to verify pass** — Expected: PASS.
- [ ] **Step 5: Commit** — `feat: token/ttft/hit formatters`

### Task 3: Tiered table with left-aligned numerics

**Files:**
- Modify: `src/ui/requests.rs`
- Test: `tests/render.rs`

- [ ] **Step 1: Write the failing tests**

```rust
#[test]
fn requests_table_width_tiers() {
    let app = app_with_12_requests();
    for (cols, expect) in [(140usize, &["PROMPT", "CACHE", "TTFT", "HIT%"][..]),
                           (120, &["PROMPT", "CACHE", "TTFT"][..]),
                           (100, &["OUT", "TOK/S", "DUR"][..]),
                           (80, &["OUT", "TOK/S"][..])] {
        let buf = render_dashboard(cols, 34, &app);
        let header = rows(&buf).iter().find(|l| l.contains("TIME")).unwrap();
        for col in expect { assert!(header.contains(col), "{cols} cols missing {col}"); }
        let row = rows(&buf).iter().find(|l| l.contains("r_3765")).unwrap();
        // numeric block left-aligned at fixed start: col 48 when SLOT shown else 26
        assert!(numeric_block_starts_at(row, if cols >= 100 { 48 } else { 26 }));
    }
}

#[test]
fn endpoint_truncates_with_ellipsis() {
    let app = app_with_path("/v1/chat/completions/very/long/path/example/here");
    let buf = render_dashboard(120, 34, &app);
    let row = rows(&buf).iter().find(|l| l.contains("r_3765")).unwrap();
    assert!(row.contains('…'));
}
```

Helpers `numeric_block_starts_at` / `rows` in tests/render.rs if absent.

- [ ] **Step 2: Run to verify fail** — Expected: FAIL (old right-aligned layout).
- [ ] **Step 3: Implement** — column plan per spec v8 tiers (≥140 / ≥120 / ≥100 /
  <100); fixed widths OUT 7, TOK/S 7, DUR 6, PROMPT 7, CACHE 7, TTFT 6, HIT% 5;
  ENDPOINT capped 24 with `…`; numeric block left-aligned at col 48 (SLOT/
  ENDPOINT shown) or col 26; missing values `–`.
- [ ] **Step 4: Run to verify pass** — Expected: PASS.
- [ ] **Step 5: Commit** — `feat: tiered requests table with left-aligned numerics`

### Task 4: Full verification

- [ ] **Step 1:** detached `cargo test` RC=0 (all suites incl. new tests).
- [ ] **Step 2:** detached `cargo build --release` RC=0; reinstall via
  `install -m 755` to `~/.local/bin/basalt-tui`.
- [ ] **Step 3:** pty smokes via `script -qec` at 120 and 140 cols over live
  :8080 read-only: tiered headers visible, K-notation values, zero panics, clean q.
- [ ] **Step 4:** commit any fixes; report tests/commit/deviations.

## Self-review notes

- Spec coverage: v8 items 1-6 map to tasks 1-4; tiers + formats tested.
- No placeholders: code blocks real; helper names defined inline.
- Type consistency: field names match Task 1; formatter names match Task 2 and
  are reused in Task 3; tier thresholds identical to spec.
