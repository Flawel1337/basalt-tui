# basalt-tui — design spec (v1, 2026-12-09)

Owner-approved decisions: multi-instance list with switch key (B); observer + light server
actions (B); stack Rust + ratatui (approach 3). Style target: Strata Monitor / btop — dark,
monospace, boxed panels, unicode sparklines, colored accents, keymap footer bar.

## Purpose
A terminal dashboard to monitor one or more running Basalt inference servers at a glance,
with drill-down views mirroring the web dashboard tabs (Requests / Slots / Hardware / Logs).

## Architecture (single binary, small modules)
- `main.rs` — CLI args, terminal setup (crossterm raw mode), event loop, resize handling.
- `config.rs` — TOML config load/save; instance list; key resolution.
- `api.rs` — reqwest client (rustls), serde structs mirroring `/metrics` JSON keys
  (`engine, live, requests, best, experts_map, gaps, totals, conversation, hardware,
  hardware_static, history, models, swap, startup`), Bearer auth; action POSTs.
- `state.rs` — app state: instances, active index, view, freeze flag, per-metric ring buffers
  (120 samples) for sparklines, status-line messages, poll health.
- `ui/mod.rs` + views: `overview.rs`, `requests.rs`, `slots.rs`, `hardware.rs`, `logs.rs`.
- `ui/widgets.rs` — Sparkline, Bar/Gauge, BoxedPanel, Table helpers (unicode blocks).
- `ui/theme.rs` — 2-3 palettes (strata-green-on-dark default; btop multicolor alt), `t` cycles.

Deps: ratatui, crossterm, tokio, reqwest (rustls-tls + json), serde, serde_json, toml,
anyhow/thiserror, unicode-width.

## Views & keys (footer keymap bar, strata-style)
- `1` Overview — hero row: decode tok/s + sparkline, prefill tok/s + sparkline, experts %
  (VRAM/PCIe/RAM split), GPU strip (temp/power/util sparklines), recent-requests mini table,
  totals strip (requests / prompt / output / uptime).
- `2` Requests — recent requests table (time, id, slot, endpoint, output, tok/s, duration);
  `/` filter by text.
- `3` Slots — per-slot panels: last request tok/s, context fill bar (used/max), drafting
  acceptance %, expert-lookup split (VRAM/peer/RAM/SSD), draft stats.
- `4` Hardware — GPU panel (util, temp, power vs limit, VRAM used/total, PCIe in/out, clock,
  throttle), CPU/RAM panels with sparklines, mirroring web Hardware tab.
- `5` Logs — live stream from `/api/logs`; `a` all / `w` warnings-only filter.
- Global: `Tab`/`Shift-Tab` switch instance; `u` unload/load model (POST /unload, /load);
  `x` evict conversation cache (POST /api/monitor/clear); `b` open instance URL in browser;
  `Space` freeze rendering; `r` force refresh; `t` theme; `?` help overlay; `q` quit.

## Data flow
- Per-instance tokio poller: ACTIVE instance full `/metrics` at 1 Hz (configurable
  `--interval`); idle instances cheap `/health` at 10 s for up/down + state dots in header.
- Snapshots push through mpsc channel into state; ring buffers derive sparkline series.
- Freeze halts rendering updates but keeps collecting (strata "Space freeze" semantics).
- Actions: optimistic status-line message ("Unloading…"), confirmed/failed by next poll.

## Config & auth
- `~/.config/basalt-tui/config.toml`; seed default: one instance
  `name = "desktop", url = "http://127.0.0.1:8081"`, key `file:~/.config/basalt/api-key`.
- Key field forms: `file:PATH`, `env:NAME`, or literal string. Keys never printed.
- CLI overrides: `--url`, `--key-file`, `--interval`, `--config`.

## Server endpoints (grounded in basalt serve/ source)
- GET: `/metrics`, `/health`, `/slots`, `/api/logs`, `/api/monitor`, `/models`, `/status`, `/props`.
- POST actions: `/load`, `/unload`, `/sleep`, `/wake`, `/api/monitor/clear`.
- All behind Bearer key when `api_key: true`.

## Error handling
- Connection refused / 401: header state shows `offline` / `unauthorized`; last data dims;
  retry with backoff 1 s → 10 s cap; never panic.
- Malformed JSON: skip snapshot, one status-bar note.
- Terminal < 80 cols: compact single-column fallback layout.

## Testing
- Unit: config parse (all key forms), ring-buffer push/evict, formatters (tok/s, GiB,
  duration, percentages), widget renders via ratatui `TestBuffer` at fixed sizes.
- Integration: tiny fixture mock-server (axum or hand-rolled) serving sample `/metrics` +
  action routes; poll + action flows tested hermetically.
- Manual: run against live desktop instance on the node.

## Toolchain & install (node currently has NO rust)
- User-space rustup (no sudo): `curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y`,
  then `source $HOME/.cargo/env`.
- `cargo build --release`; install copy to `~/.local/bin/basalt-tui`. Runs over SSH anywhere.

## Non-goals (v1)
- No prompt queueing / mini-client (owner chose observer+light-actions, not full control).
- No history database or persistent request log beyond ring buffers.
- No Windows-specific support beyond ratatui defaults.

## Wireframe (Overview)
```
+ Basalt - desktop -- Qwen4-35B-A3B-Abliterated ---------------------- [LIVE] +
| 1 Overview  2 Requests  3 Slots  4 Hardware  5 Logs      Tab: instance      |
| DECODE 301.6 tok/s    PREFILL 2,001 tok/s    EXPERTS 97.3% VRAM             |
| _..::++  last 539 tok  _..::++ 38,578 tok-98%   [########]-- 2.7% RAM       |
| GPU 46C 199W util 12%   _..::++ power                                   |
| r_3019 s1 chat 539 tok 301.6 tok/s 2.1 s  -  3,019 req - up 94.4 h          |
+---------------------------------------------------------------------------+
| 1-5 views * Tab instance * u unload * x evict * b browser * Space freeze     |
+---------------------------------------------------------------------------+
```

---

## v2 — dense single-view layout (owner-approved 2026-12-09)

Owner feedback on v1: the tabs underuse the window; combine them; logs may stay separate.
Chosen scheme: **A with `l` toggle** — one dense Dashboard view; logs is an in-place
toggleable panel, not a tab.

### Layout (single view)
- Hero strip (row 1): DECODE tok/s + sparkline | PREFILL tok/s + sparkline | EXPERTS %
  bar (VRAM/PCIe/RAM split) | GPU compact (temp, power, util + sparkline).
- Row 2: SLOTS panel | HARDWARE panel side by side. Slots: per-slot context fill bar,
  draft acceptance, expert lookups. Hardware: GPU util/temp/power vs limit, VRAM
  used/total, PCIe, CPU/RAM bars + sparklines.
- Row 3: RECENT REQUESTS full-width table (time, id, slot, endpoint, out, tok/s, dur)
  with `/` text filter.
- Row 4: totals strip (requests, prompt tokens, cache-written, uptime) + keymap footer.
- `l` toggles a LOGS panel in place above the totals strip (bottom Min area); the
  dashboard rows compress while it is open. `w` toggles warnings-only inside the panel.
- Removed: 1-5 view switching. Kept: Tab/Shift-Tab instance switch, u unload/load,
  x evict cache, b browser, Space freeze, r refresh, t theme, ? help, q quit, / filter.
- Responsive: >=100 cols full grid; <100 cols SLOTS stacked above HARDWARE; <80 cols
  compact single column (v1 fallback retained).

### Data & tests
- Poller unchanged (1 Hz /metrics + /slots + /api/logs); the logs panel renders only
  while open, polling continues regardless.
- Extend render tests: dashboard with/without logs panel, with/without filter, empty and
  populated data, and the narrow-width path.

### Wireframe
```
+ Basalt - desktop - Qwen4-35B-A3B-Abliterated ---------------------- [LIVE] +
| DECODE 269..  PREFILL 736k..  EXPERTS [######]-- 94%  GPU 44C 41W ..      |
+------------------------------+------------------------------------------+
| SLOTS                        | HARDWARE                                 |
| s0 ctx 39K/262K [###]-- 65%  | GPU0 44C 41/360W util 4% [..]            |
| s1 idle - draft 68%          | VRAM [########]-- 14.8/15.9G               |
|                              | CPU 3% - RAM 33/62G - PCIe 0%              |
+------------------------------+------------------------------------------+
| RECENT REQUESTS   [/] filter                                             |
| 11:07:16 r_3119 s0 /v1/chat/completions  191 tok  269.1 tok/s  0.9 s     |
+---------------------------------------------------------------------------+
| 3,109 req - 272.8M prompt - 4.8M cache - up 3.9d             [keymap]     |
+---------------------------------------------------------------------------+
```

### v2.1 — EXPERTS MAP panel (owner addendum 2026-12-09)

TUI version of the web dashboard's hex expert map, as a full-width row between the
SLOTS|HARDWARE row and RECENT REQUESTS.

- Source: `/metrics` `experts_map` = {total, window_s, tier[640], routed[640],
  recent[640]} (tier/routed/recent are per sampled expert; indices align).
- Grid: one char per sampled expert, row-major; cells = inner_width * rows with rows
  2-3 (shrink to 1 when the logs panel is open or width <100 cols); when
  tier.length > cells, stride-sample evenly; caption shows "{shown} of {total} shown".
- Encoding mirrors the web hex map (app.js: "Colour: where it lives. Brightness:
  lookups in the last seconds. Ember edge: looked up from RAM in the last second"):
  - symbol = where it lives (tier index -> vram/peer/ram/ssd): `█ ▓ ▒ ░`
  - color brightness = routed lookups within window_s (4 shades of the tier colour)
  - recent[i] < 1.0 -> ember accent colour (the web's "ember edge")
- Caption/legend line: `█ VRAM  ▓ peer  ▒ RAM  ░ SSD · bright = recent lookups ·
  ember = lookup <1s`.
- Tests: render test asserts grid rows adapt to width with the stride caption, and an
  empty experts_map renders a caption-only panel without panicking.

### v3 — btop-style readability polish (owner feedback 2026-12-09, screenshots)

Owner: DECODE/PREFILL solid bars hard to read; hardware history graphs hard to read
when filled; filled-vs-unfilled bar pattern works well; experts map could look cooler.

1. **DECODE/PREFILL history graphs (btop gpu-totals style):** replace the solid fill
   bar with a fine-grained character history graph over the 120-sample ring buffer:
   ramp chars scaled to a recent-max horizon with a small `max NNN` label; the value
   stays as big text above, sub-line below. Height encodes the rate, so a fully
   "filled" moment is still readable as shape, not color mass.
2. **HARDWARE history graphs:** same fine-grained ramp/braille character style for the
   CPU and RAM history rows (and GPU util history) so filled states stay readable;
   the filled-vs-unfilled gauges (GPU0/VRAM/CPU/RAM) stay as they are — owner likes
   that pattern.
3. **EXPERTS MAP cooler:** hex glyphs echoing the web map — `⬢` for ember cells
   (lookup <1 s), `⬡` otherwise; colour = tier (vram/peer/ram/ssd) with 4 brightness
   shades by routed count. Config key `map_glyphs = "hex" | "blocks"` (default hex,
   blocks = current v2 symbols as fallback for fonts without hex glyphs). Caption and
   legend updated to match the active glyph mode.
4. **Tests:** render tests for the graph widget (ramp selection across fill levels
   including 100% filled, max-label formatting) and for both map glyph modes; existing
   layout tests must stay green.
5. Layout, keys, panels, data flow unchanged — this is a rendering-only revision.

### v4 — btop-style hardware panel + colour-coded values (owner feedback 2026-12-09)

Owner: v3 HARDWARE panel "totally unreadable" (solid slabs, duplicated CPU/RAM
labels, no breathing room); wants btop-style rows (screenshots 2-3) and btop's
colour-coded values; temperatures must render as "46 °C" (space + degree).

1. **HARDWARE panel rebuilt btop-style.** One row per metric: fixed-width label,
   discrete-segment meter (filled vs unfilled, never a solid slab), then colour-
   coded values. Rows: GPU (util % + temp + power W of limit), VRAM (GiB of total),
   CPU (util %), RAM (GiB of total). Value colours per kind — percent green
   (accent), temperature blue, power cyan, memory violet — new theme keys
   temp/power/mem present in all 3 palettes.
2. **Breathing room + separate history section:** blank line between gauge group
   and history group; history graphs (gpu util, cpu, ram) get their own labelled
   rows with ramp chars + `max NNN`, blank-line separated from gauges; the v3
   duplicate CPU/RAM graph rows (same labels as gauges) are removed. PCIe rx/tx
   stays as a text row at the panel bottom.
3. **Global unit formatting:** temperature "NN °C" (space + degree sign) everywhere
   (hero GPU tile included), power "N / N W", memory "N.N / N.N GiB" — one
   formatter set reused by all views.
4. **Tests:** render tests assert hardware row structure (segment meters, coloured
   value spans per kind, " °C" formatting) and panel behaviour at tight heights;
   existing tests stay green.
5. Keys, layout rows, other panels and data flow unchanged — rendering only.

Wireframe:
```
| HARDWARE                                                          |
|  GPU   ██████░░░░░░░░░░░░   2%   44 °C   35 / 360 W               |
|  VRAM  ██████████░░░░░░░░   14.8 / 15.9 GiB                       |
|  CPU   █░░░░░░░░░░░░░░░░░   1%                                    |
|  RAM   ██████░░░░░░░░░░░░   34.4 / 62.7 GiB                       |
|                                                                   |
|  gpu util  ▁▂▃▅▂▁▂▃▄▂▁  max 16                                    |
|  cpu       ▁▁▂▁▁▁▂▃▂▁▁▂  max 2                                     |
|  ram       ▃▂▂▁▁▂▃▅▂▁▁▂  max 55                                    |
|  PCIe      rx 14 MB/s · tx 7 MB/s                                 |
```

### v5 — hardware panel breathing room + cube meters (owner feedback 2026-12-09)

Owner: v4 panel "super clamped and not readable"; needs space between the HARDWARE
rows; history labels are lower case; right-side values overflow; meters must be
small cubes like btop, not filled bars.

1. **Discrete cube meters:** filled `▰` / unfilled `▱` (square glyphs with built-in
   gaps, btop-like) instead of solid `█`/`░` runs; >=1 filled segment for any
   non-zero usage stays.
2. **Reserved value columns:** every row reserves its value column up front (longest
   value string per row kind, e.g. GPU "100 % 100 °C 999 / 999 W"), meter width =
   inner width minus label minus reserved value column — values can never overflow
   or collide with the meter at 90/120/140 cols.
3. **Row breathing room:** one blank line between gauge rows (GPU0, VRAM, CPU, RAM)
   and between history rows; SLOTS|HARDWARE Min raised to 16; at tight heights
   (<32-row terminals) inter-row blanks collapse to group separators only
   (GPU+VRAM block, CPU, RAM, history block), history trims before gauges.
4. **Title-case history labels:** `GPU util`, `CPU`, `RAM` (matching the gauge
   label style); PCIe row label stays `PCIe`; max label right-aligned in its own
   reserved column.
5. **Tests:** render tests assert cube glyphs, reserved value column (no overflow
   at 90/120/140 cols), Title-case labels, blank-line spacing and the tight-height
   collapse; existing tests stay green.
6. Keys, other panels, data flow unchanged — rendering only.

Wireframe:
```
| HARDWARE                                                              |
|  GPU0  ▰▰▰▰▰▰▰▱▱▱▱▱▱▱▱▱   5%  46 °C  58 / 360 W                     |
|                                                                       |
|  VRAM  ▰▰▰▰▰▰▰▰▰▰▰▰▱▱▱▱▱  14.9 / 15.9 GiB                           |
|                                                                       |
|  CPU   ▰▰▰▱▱▱▱▱▱▱▱▱▱▱▱▱▱  1%                                         |
|                                                                       |
|  RAM   ▰▰▰▰▰▰▰▰▰▰▱▱▱▱▱▱▱  37.0 / 62.7 GiB                           |
|                                                                       |
|  GPU util  ▁▂▃▅▂▁▂▃▄▂▁▂▃▄  max 26                                    |
|  CPU       ▁▁▂▁▁▁▂▃▂▁▁▂▁▁  max 6                                      |
|  RAM       ▃▂▂▁▁▂▃▅▂▁▁▂▃▂  max 59                                    |
|                                                                       |
|  PCIe     rx 6 MB/s · tx 3 MB/s                                      |
```

### v6 — dashboard vertical fill (owner feedback 2026-12-09)

Owner: after v5 the bottom keymap bar is no longer visually sticky — a huge blank
band sits between the totals strip and the footer, and RECENT REQUESTS shows only
2 lines although there is space for more.

1. **RECENT REQUESTS is the flexible filler zone:** it grows to consume all
   leftover vertical space (min 6 table rows at 34-row terminals, showing as many
   of the 12 ring-buffer requests as fit), so the dead band disappears; footer and
   totals stay bottom-anchored right below the content.
2. **Layout rule:** fixed zones (header, hero strip, SLOTS|HARDWARE, EXPERTS MAP,
   totals, footer) keep their v5 minimums; the requests zone takes the remainder
   (Max = all 12 when the terminal is tall enough); on very tall terminals (>40
   rows) surplus still goes to requests first, then to extra EXPERTS MAP rows.
3. **Tests:** render tests at 34 rows assert the requests table shows >= 8 request
   rows and no blank band > 1 row between the totals strip and the footer; at 40+
   rows all 12 requests render.
4. Cube meters, spacing, labels, colors and all keys unchanged — layout fill only.

Wireframe:
```
| RECENT REQUESTS — 12 shown                                         |
| TIME        ID      SLOT  ENDPOINT                OUT   TOK/S  DUR |
| 12:55:25   r_3511   s0   /v1/chat/completions   3,648  279.4 13.7s |
| 12:55:19   r_3510   s1   /v1/chat/completions     889  265.3  3.5s |
| ... (as many of the 12 as fit; footer + totals hug the content)    |
| idle · 3,511 req · 311,484,456 prompt · 5,510,612 cache · up 4.0 d |
| Tab instance · u model · x evict · b browser · ... · q quit        |
```

### v7 — hardware panel merged rows (owner-approved direction C, 2026-12-09)

Owner picked direction C (meter + sparkline merged per row) with two refinements:
values aligned in one fixed column, and the space between value and unit removed.

1. **Row grammar (fixed columns):** `LABEL(6) │ cube meter(14, ▰/▱) │ sparkline(10,
   ramp chars over the ring buffer) │ value column`. Rows: GPU0 (util %, temp,
   power), VRAM, CPU, RAM. The separate history section and the blank-row spacing
   from v5/v6 are removed — history lives inline next to each gauge.
2. **Value column:** the value group starts at a FIXED column on every row (wide
   mode ≥100 inner cols: start col 34; narrow mode <100: sparkline drops out and
   the value column starts at col 24, direction-A fallback). Meter and sparkline
   widths are constant so the value column never shifts. Inline sparklines scale
   to the recent-window max; the v5/v6 `max NNN` horizon labels are dropped in
   merged rows (the value column already carries the current value).
3. **Tight units (supersedes the v4 spaced-unit rule):** `NN°C`, `N / NW` style
   power `26 / 360W`, memory `14.8 / 15.9GiB`; percent unchanged (`2%`). The
   formatter set is global — hero tiles and every other view use the tight forms.
4. **Panel budget:** zone shrinks to ~8 rows (title + 4 gauge rows + conditional
   PCIe row); the freed rows flow to the RECENT REQUESTS filler zone (v6 rule).
5. **Colours unchanged:** percent green, temp blue, power cyan, memory violet.
6. **Tests:** render tests assert the fixed value-column start across all rows in
   both width modes, tight unit strings (`°C`/`W`/`GiB` without space), sparkline
   present ≥100 cols and absent <100, and the ~8-row panel budget; existing tests
   updated where v4/v5 spacing assumptions change.
7. Keys, data flow, other panels unchanged.

Wireframe:
```
| HARDWARE                                                                   |
|  GPU0  ▰▰▰▰▰▰▰▱▱▱▱▱▱  ▁▂▄▆▂▁▂▄▆   2%  44°C  26 / 360W                     |
|  VRAM  ▰▰▰▰▰▰▰▰▰▱▱▱▱  ▁▁▃▃▁▁▂▂   14.8 / 15.9GiB                           |
|  CPU   ▰▰▰▰▰▱▱▱▱▱▱▱▱  ▁▁▂▁▁▁▂▃▂   1%                                      |
|  RAM   ▰▰▰▰▰▰▰▰▰▰▱▱▱  ▃▂▂▁▂▃▅▂▁  35.1 / 62.7GiB                           |
```

### v7.1 — transient status lifecycle (owner bug report 2026-12-09)

Owner: pressing `r` shows "Refreshing..." forever and appears to do nothing.
Root cause in src/main.rs: `app.status` is set on key/action events (lines ~305,
317, 330, 339: error, evict, browser, refresh) but is never reset — the refresh
fetch itself runs (poller select arm wakes and refetches), only the label sticks.

1. **Clear transient status on success:** when a successful poll message
   (Metrics/Slots/Logs/Health) arrives for the ACTIVE instance, set
   `app.status = None` and `app.dirty = true` — this retires "Refreshing...",
   "Evicting conversation cache..." and "Opened <url> in browser" after the next
   successful poll (~1 s), while error statuses also retire on the next success.
2. **No behaviour change otherwise:** refresh signal still wakes the poller
   immediately; keymap and rendering unchanged.
3. **Tests:** integration test — press `r` (status == "Refreshing..."), feed a
   successful Metrics msg for the active instance, assert status cleared; same
   for the evict action message.
4. Rendering/layout/keys untouched.

### v8 — requests table width usage (owner-approved 2026-12-09)

Owner: right-hand numeric columns should be left-aligned (not hugging the panel
edge) and the freed middle used for more info. Live /metrics request entries
already carry prompt_tokens, reused, ttft_s, hit_rate, finish — surface them.

1. **RequestInfo extension:** add `prompt_tokens: Option<i64>`,
   `reused: Option<i64>`, `ttft_s: Option<f64>`, `hit_rate: Option<f64>` parsed
   from the existing /metrics request fields (no API change). `finish` parsed and
   stored but not displayed in v8 (reserved).
2. **Alignment:** left columns `TIME(9) ID(7) SLOT(4) ENDPOINT` with ENDPOINT
   capped at 24 chars (truncate with `…`); numeric columns LEFT-ALIGNED starting
   at a fixed column: col 48 inner when SLOT/ENDPOINT are shown, col 26 when they
   are not. Columns append rightward per tier; every numeric column fixed width.
3. **Width tiers:**
   - ≥140 cols: TIME ID SLOT ENDPOINT OUT TOK/S DUR PROMPT CACHE TTFT HIT%
   - ≥120: same minus HIT%
   - ≥100: TIME ID SLOT ENDPOINT OUT TOK/S DUR
   - <100: TIME ID OUT TOK/S (SLOT/ENDPOINT drop first)
   Widths: OUT 7, TOK/S 7, DUR 6, PROMPT 7, CACHE 7, TTFT 6, HIT% 5.
4. **Formats:** PROMPT/CACHE in K-notation (`117.9K`), TTFT as `0.34s`,
   HIT% as `89%`; missing values render as `–` within the fixed width.
5. **Tests:** render tests per tier (140/120/100/80 cols: column presence,
   fixed numeric start, truncation, K-notation); integration test for the new
   RequestInfo fields parsing.
6. Keys, panel layout, filler rules unchanged.

### v9 — slots panel fixed grid (owner-approved direction B + ctx column, 2026-12-09)

Owner: declutter SLOTS; bars and every text group on shared fixed columns, ctx
included. Direction B (bar-first) with the ctx value given its own aligned
column.

1. **Row-1 column plan (all slots share it):**
   `sN`(3) │ `state`(8, e.g. idle/decoding) │ meter bar fixed start, width 20
   (bracket style `[▰…▰]` as now) │ percent fixed column (7 wide, right-aligned,
   `0.0%`/`42.8%`) │ `ctx` label fixed column (4 incl. trailing space) │ ctx
   value right-aligned in a 10-wide band (`     0/262K`, `112K/262K`).
2. **Row-2 stats line:** indented to the meter-bar start column (fixed), identical
   indent for every slot; content unchanged (draft · VRAM · PCIe · RAM · look/s).
3. **Narrow tiers:** the full grid needs ~52 inner cols (sN 3 + state 8 + meter
   20 + pct 7 + ctx label 4 + ctx value band 10, +1 margin); <54 inner cols per
   half-panel drop the ctx column, <38 also drop the percent (bar + label + state
   survive); no variable-width pushes — every column start is a constant. At a
   120-col window (inner ~58) the full grid incl. aligned ctx shows.
4. **Data/keys/layout unchanged:** slot state text, bar fill semantics and the
   SLOTS|HARDWARE row split stay as in v6/v7; only the row grammar changes.
5. **Tests:** render tests assert fixed column starts for bar/pct/ctx-value across
   ≥2 slots and both width tiers; existing slots tests updated for the new grid.
6. Wireframe:
```
s0  idle    [▰▰▰▰▰▰▰▰▰▰▰▰▰▰▰▰▰]    0.0%  ctx     0/262K
    draft 65.7% · VRAM 94.6% · PCIe 0.0% · RAM 5.4% · look/s 0
s1  idle    [▰▰▰▰▰▰▰▰▰▰▰▰▰▰▰▰▰]   42.8%  ctx   112K/262K
    draft 57.8% · VRAM 96.4% · PCIe 0.0% · RAM 3.6% · look/s 0
```

### v9.2 — slots pct/ctx separator (owner feedback 2026-12-09)

Owner screenshot: "ctx is too close to the percentage number" — the v9 grid put
the ctx label directly against the right-aligned percent band (`0.0%ctx`).

1. **Separator:** insert a 2-space gap between the percent band (7 wide) and the
   `ctx` label column; all other column widths/starts unchanged.
2. **Grid width recompute:** full grid = 3+8+20+7+2+4+10 = 54 inner cols; the
   ctx-drop tier threshold moves from inner <54 to inner <56; pct-drop (<38)
   unchanged.
3. **Wireframe after:**
```
s0  idle    [██████████████████]   0.0%  ctx     0/262K
    draft 68.6% · VRAM 93.2% · PCIe 0.0% · RAM 6.8% · look/s 0
s1  idle    [██████████████████]  44.6%  ctx   117K/262K
    draft 60.3% · VRAM 96.5% · PCIe 0.0% · RAM 3.5% · look/s 0
```
4. **Tests:** tier test updated (full grid at inner ~58-64 includes the 2-space
   gap: assert gap between pct band end and ctx label start == 2); alignment
   assertions unchanged.

### v10 — slots fluid meter, lean right block (owner-picked direction B, 2026-12-09)

Owner: bars can take more width; reserve a fixed amount on the right for the
current/max tokens. Chosen option B.

1. **Fluid meter:** the bracketed meter stretches from after the state column to
   the right reservation: meter width = inner − 27 (left block sN 3 + state 8 =
   11, plus 16 reserved right), minimum 10; surplus width always lands in the
   meter.
2. **Fixed right reservation (16):** 2-gap + `ctx` label (4) + value band (10,
   right-aligned current/max e.g. `122K/262K`). The reservation never shifts.
3. **Percent relocation:** the percent leaves row 1 and joins the stats line as
   its second item (`draft 62.6% · 0.0% · VRAM … · look/s 0`), format unchanged.
4. **Tiers:** inner < 37 drops the ctx column (meter = inner − 11, min 10); the
   stats line stays indented to the meter start at every width. No fixed bar
   width remains.
5. **Tests:** meter width grows with inner (assert widths differ at inner 60 vs
   100 and equal the inner − 27 formula, min 10); ctx band right-alignment and
   reservation constancy across slots; pct present in stats line at all tiers.
6. Wireframe at inner ~96:
```
s0  idle  [████████████████████████████████████████████████]  ctx    0/262K
    draft 62.6% · 0.0% · VRAM 93.2% · PCIe 0.0% · RAM 6.8% · look/s 0
s1  idle  [██████████████████████████████████████░░░░░░░░]  ctx  122K/262K
    draft 59.3% · 46.5% · VRAM 97.1% · PCIe 0.0% · RAM 2.9% · look/s 0
```

### v11 — experts map inverted-ember mosaic (owner-picked direction B, 2026-12-09)

Owner: optimize the experts map, cooler variants. Chosen B (inverted-ember
mosaic) on top of the A optimizations.

1. **Adaptive coverage:** map rows adapt to available panel height (min 3, max
   8); stride-sample so shown count ≈ rows × inner cols (e.g. ~354 on a 3-row
   grid at a 120-col window, up to ~944 on tall terminals — replaces the old
   fixed 640 cap); caption reports `N of TOTAL shown`.
2. **Relative heat:** routed brightness = 4 shades quantiled against the current
   window max (not absolute counts), so light traffic still shows contrast.
3. **Inverted ember tiles:** experts with `recent < 1.0s` render as inverted
   tiles — ember background, dark foreground hex glyph — so hot experts pop as
   lit tiles; idle experts stay quiet tier-colored hexes (⬡) with the relative
   brightness shades. Tier colors unchanged (vram/peer/ram/ssd palette).
4. **Inline legend strip:** one thin row above the map with colored block
   swatches per tier (`█vram █peer █ram █ssd`), shown when inner ≥ 60 cols,
   skipped otherwise (caption then carries the legend).
5. **Caption:** `N of 10240 shown · [tile] = hot (<1s) · brightness = routed
   (relative)`; empty experts_map degrades to caption-only without panicking.
6. **Tests:** row count adapts across panel heights (3–8); ember cell carries
   inverted style (bg = ember) in TestBuffer; 4 brightness shades produced on
   skewed routed data; legend strip present at wide / absent at narrow; stride
   coverage ≥1280 at 120-col window.
7. Wireframe:
```
EXPERTS MAP
█vram █peer █ram █ssd                       (inline swatches)
⬡ ⬡ [⬡] ⬡ ⬡ ⬡ [⬡]  ⬡ ⬡ ⬡ [⬡] ⬡ ⬡ ⬡ ⬡  ⬡ ⬡ [⬡] ⬡ ⬡ ⬡ ⬡ 
 ⬡ ⬡  ⬡ [⬡]  ⬡  ⬡ ⬡ ⬡ ⬡ ⬡ [⬡] ⬡ ⬡  ⬡ ⬡  ⬡ ⬡ [⬡] ⬡ ⬡ ⬡ ⬡ 
1280 of 10240 shown · [⬡] = hot (<1s) · brightness = routed (relative)
(brackets = inverted ember tile; swatch colors per tier)
```

### v12 — experts map selective ember + self-explaining caption (owner-picked A + caption fix, 2026-12-09)

Owner: map looks too bright (ember fires everywhere); also asked what the
coverage caption means — it only changes with window size, which reads as
"frozen". Chosen direction A plus caption clarification.

1. **Selective ember:** inverted tile (ember bg, dark fg hex) only when
   `recent < 1.0s` AND the expert's window-routed is in the **top decile** of
   the current sample; "hot" means hot, not "touched at all".
2. **Calm field:** all other cells render as a **dim** single muted shade per
   tier (no background fills); routed activity shown as 2-3 subtle glyph-shade
   steps (dim → mid) within the tier hue.
3. **Self-explaining caption:** `N of TOTAL experts sampled · R×C grid ·
   [tile] = hot (<1s, top decile) · shades = routed` where N = rows × inner
   cols (stride) and R×C are the live grid dimensions — the caption changes
   with window size/height by construction and states why.
4. **Legend strip unchanged:** inline swatches at inner ≥ 60, caption-carried
   legend below that; empty experts_map still degrades to caption-only.
5. **Tests:** ember selectivity on skewed routed data (only top-decile + recent
   invert); dim shades present for non-hot cells; caption contains the grid
   dimensions `R×C`; coverage N == rows × inner; empty-map degradation.
6. Wireframe:
```
EXPERTS MAP
█vram █peer █ram █ssd
· · · [⬢] · · · · · [⬢] · · · · [⬢] · · · · · · [⬢] · · · · ·
· · [⬢] · · · · · · · [⬢] · · · · · · · [⬢] · · · · · · · ·
640 of 10240 experts sampled · 3×213 grid · [⬢] = hot · shades = routed
(brackets = inverted tile; hexes dim per tier, 2-3 shade steps = routed)
```

### v13 — experts map dark field + text-only legend (owner feedback 2026-12-09)

Owner: "still the whole stuff is orange, this is too bright. also hate the
colored blocks before vram peer etc". Screenshot shows the field rendering as a
solid ember-background band with dark dots, and the legend leading with
saturated color blocks.

1. **Dark field:** map cells keep the default panel background (no fills
   anywhere in the field); tier identity comes from the glyph FOREGROUND color
   (dim tier hue, 3-step shade by routed tercile). Ember inverted tiles stay
   reserved for the v12 gate (recent < 1s AND top decile) and remain the only
   background-painted cells — sparse orange pops on a dark grid.
2. **Text-only legend with dot markers:** drop the colored block swatches; the
   legend line is a small dot glyph (`•`, same style as the header instance
   dot) in the dim tier hue followed by the tier name in text —
   `• vram · • peer · • ram · • ssd`. Inline strip at inner ≥ 60, folded into
   the caption below that. No block glyphs in the legend row.
3. **Brightness guarantee:** dim shades [0.30, 0.45, 0.60] apply to foreground
   luminance of the tier hue; panel background untouched. Ember tiles keep
   ember bg + dark fg (unchanged from v12).
4. **Tests:** field cells carry default background (assert bg == default on non-
   ember cells); legend row contains tier names and no '█' block glyphs; ember
   selectivity and caption grid-dims assertions unchanged; empty-map degradation
   unchanged.
5. **Glyph size + row density (owner add-on 2026-12-09 15:26):** idle field
   glyphs use the FILLED hexagon ⬢ in the dim tier hue (was outline ⬡) for a
   bigger read; ember tiles unchanged (⬢ on ember bg). Grid rows pack
   contiguously — no blank spacer rows between map rows — so the 3-8 row cap
   delivers denser coverage per panel height.
6. Wireframe:
```
EXPERTS MAP
• vram · • peer · • ram · • ssd               (dot = dim tier hue, no blocks)
· · · [⬢] · · · · · [⬢] · · · · [⬢] · · · · · · [⬢] · · · · ·
· · [⬢] · · · · · · · [⬢] · · · · · · · [⬢] · · · · · · · ·
640 of 10240 experts sampled · 6×138 grid · [⬢] = hot (<1s, top decile)
(brackets = inverted ember tile; dots = dim tier-hue glyphs on dark bg)
```

### v14 — experts map warm tint (owner-picked option A, 2026-12-09)

Owner: "the expert map looks way too bright with this orange backgrounds...
the hexagons should not look that overwhelming... active can have fill color
(orange) but more subtle, not that hard and not such orange blocks around the
hexagon. Also we can have colors for the legend which are brighter, just not
blocks." The v13 dark field is right, but hot tiles still render as solid
ember-background slabs — the "orange blocks" complaint.

1. **Warm-tint hot tiles:** hot tiles (v12 gate UNCHANGED: `recent < 1s` AND
   routed ≥ top decile of the current sample) render a *dimmed warm tint*
   background instead of the solid ember slab. The tint is derived, not a new
   theme field: `tint = bg + (ember − bg) × 0.30` per channel, rounded — so
   all three palettes get the treatment automatically:
   - strata: bg `#1a1b26`, ember `#f38c5a` → tint `#5B3D36`
   - btop: bg `#121318`, ember `#ef8a62` → tint `#54372E`
   - amber: bg `#18140c`, ember `#e8834a` → tint `#56351F`
   The hexagon glyph on hot tiles is FULL bright ember (filled ⬢ unchanged).
   The old `ember_fg` theme field (dark fg on the inverted slab) becomes
   unused → removed from `Theme` and all three palettes.
2. **Calm field unchanged (v13):** panel-dark background, dim tier-hue filled
   ⬢ glyphs, 3-step routed shades [0.30/0.45/0.60] by tercile.
3. **Brighter legend dots:** legend dot markers (`•`) use the FULL tier hue
   (multiplier 1.0) instead of the 0.45-dim shade; tier names stay text;
   inline strip at inner ≥ 60 / caption fold below unchanged; still no block
   glyphs anywhere in the legend row.
4. **Hot gate unchanged:** `recent < 1s` AND routed ≥ p90 of the current
   sample. Tightening the gate (e.g. top 5%) is a possible follow-up, NOT in
   scope for v14.
5. **Tests:** update hot-tile assertions (bg == per-palette tint, fg == full
   ember); legend-dot assertions (fg == full tier hue); keep v13 selectivity,
   caption grid-dims and empty-map assertions; add a unit test for the blend
   helper (`tint = bg + 0.30 × (ember − bg)`, rounded, per channel).
   Smoke-run all three palettes (strata/btop/amber) via the `script -qec`
   wrapper.
6. Wireframe:
```
EXPERTS MAP
• vram · • peer · • ram · • ssd               (dots = FULL tier hue, brighter)
· · · [⬢] · · · · · [⬢] · · · · [⬢] · · · · · · [⬢] · · · · ·
· · [⬢] · · · · · · · [⬢] · · · · · · · [⬢] · · · · · · · ·
640 of 10240 experts sampled · 6×138 grid · [⬢] = hot (<1s, top decile)
([⬢] = warm-tint bg + full-ember glyph; · = dim tier-hue glyphs on dark bg)
```

### v14.1 — Ctrl+C quit (2026-12-09)

Ctrl+C (crossterm delivers `Char('c')` + CONTROL modifier) now exits the app
from both normal and `/`-filtering mode; `q` still quits. Plain `c` stays a
no-op in normal mode and types into the filter as before. The help panel
(`q / ^C`) and compact hint (`q/^C`) advertise the alternate quit key; the
wide footer shows `^C quit` (120-col budget kept sane). Event loop is
unchanged otherwise — no test restructure; the compact-hint render assertion
is updated to the new string.

### v14.2 — help popup solid background (2026-12-09)

The `?` help popup rendered transparent: dashboard content (experts-map
hexes, RECENT REQUESTS rows) showed through between the key lines, making
the text hard to read. Root cause: `help()` rendered a
`Block::default().style(bg(t.bg))` fill and then the bordered
`widgets::panel("Help", …)` over the same rect, but the panel's own style
carried no bg, so the interior fill did not survive the block render.

Fix (small, pre-approved design; no layout/size changes): the bordered
panel now carries an explicit `.style(Style::new().bg(t.bg))`, so the
popup interior is solid theme bg regardless of block-render ordering
(ratatui 0.29 `Block::render` patches `self.style` over the whole area).
Border + "Help" title stay accent; key column accent bold, descriptions
`t.fg`, instances/theme status line `t.dim`. All 3 palettes derive the
fill from `t.bg` — no new theme fields. The compact fallback (<80 cols)
uses the same `help()`, so it gets the same fill.

Regression coverage: `help_popup_interior_solid_bg_two_palettes`
(tests/render.rs) renders the full dashboard at 120×30 with
`app.help = true` and asserts every popup-interior cell (1-col border
ring excluded; the accent "basalt-tui keys" chip line allowed) carries
an explicit `bg == t.bg` — dashboard content cannot bleed through — on
two palettes.
