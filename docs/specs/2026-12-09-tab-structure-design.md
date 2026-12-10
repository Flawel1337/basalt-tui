# basalt-tui — Tab Structure Design

**Date:** 2026-12-09
**Status:** Approved (owner, 2026-12-09 — "Totally like it")
**Branch:** `feature/tab-structure`
**Supersedes:** the v2 single-dense-dashboard layout in `docs/design.md` (logs-as-toggle-panel). Iteration history v1–v14.2 remains valid for the visual language (strata palette, btop-style panels, fluid meters, ember mosaic).

## Goal

Add tab navigation to basalt-tui while keeping the current view feeling like a dashboard. The app becomes a **pinned, always-on hero strip** (the overview) plus a **tab bar** that switches between four drill-down views. The hero never changes as you flip tabs; only the content beneath it does.

## Confirmed structure (top → bottom)

1. **Title bar** — `● basalt-tui · <instance>` left; `<endpoint> ●` connection dot right.
2. **Pinned hero strip** — four tiles, always visible, never changes across tabs:
   - **Decode** — tok/s + sparkline + active-slot count.
   - **Prefill** — tok/s + sparkline + last model.
   - **Experts** — % in VRAM + resident count + ember sparkline.
   - **GPU** — °C + watts + util% + sparkline.
3. **Tab bar** — four tabs: `Requests / Slots / Hardware / Logs`. Active tab = accent underline + tint. Badges: Requests (recent count), Hardware (warning count), Logs (⚠ warning count).
4. **Content** — the active tab's drill-down, filling the remaining height.
5. **Footer keymap** — context-sensitive keys.

## The four tabs (drill-downs)

- **Requests** — recent-requests table (`#`, model, prompt, compl, total, decode tok/s, TTFT, status pill: generating/done/queued) plus **Last request** and **Session totals** panels. Section hints: `/` filter, `x` evict.
- **Slots** — KV-cache slots as a card grid; per slot: color-coded fluid ctx meter, used/total tokens, status (active/idle/frozen), resident-expert count. Slot-summary strip (total capacity, in-use, active/idle/frozen, experts resident).
- **Hardware** — btop-style: full-width **GPU** panel (util + VRAM fluid meters; temp/power/clock/fan), **CPU** + **Memory** panels side by side, then the inverted-ember **experts mosaic** (VRAM-resident experts on a dark field, text-only legend). Reuses `experts_map.rs`.
- **Logs** — filter bar (`/` filter + warnings-only `w` toggle) over a severity-colored log stream (INFO/WARN/ERROR/DEBUG/OK) with timestamps. **Logs graduates from an in-place toggle panel to a first-class tab.**

## Navigation

- `1`–`4` jump to Requests / Slots / Hardware / Logs.
- Global keys persist across every tab: `Tab`/`S-Tab` instance, `u` unload/load, `x` evict, `b` browser, `Space` freeze, `r` refresh, `t` theme cycle, `?` help, `q`/`^C` quit.
- Tab-local keys: Requests `/` filter; Logs `/` filter + `w` warnings-only.
- The old `l` logs-toggle is **retired** (Logs is now a tab); `w` and `/` remain inside the Logs tab.

## Visual system

- Palette: **strata** (existing `theme.rs`) — bg `#1a1b26`, fg `#d8dee9`, dim `#5c6374`, accent `#7ec699`, accent2 `#89b4fa`, good `#a6e3a1`, warn `#f9e26b`, bad `#f38ba8`, ember `#f38c5a`.
- Monospace, terminal-grid aesthetic; one shared chrome (title/hero/tab-bar/footer) so spacing and alignment stay consistent across all four tabs.
- Fluid meters (gradient fill + skewed bright "head") for ctx / util / VRAM; block sparklines (`▁▂▃▅▆▇`) for hero tiles.

## Reuse (do not rebuild)

- Existing view modules `requests.rs`, `slots.rs`, `hardware.rs`, `logs.rs`, `experts_map.rs` — adapted to render as full-content drill-downs.
- `theme.rs`, `widgets.rs` unchanged (extended only if a shared meter/spark helper is warranted).
- Existing polling/API layer (`api.rs`, `state.rs` data) unchanged — **no new endpoints**.

## Non-goals

- No new data sources or API endpoints.
- No persistence / history-DB changes (ring buffers stay).
- No mouse/click navigation — keyboard-first, consistent with the current TUI.

## Acceptance

- `cargo test` green — render tests updated to assert: hero always rendered, tab bar shows 4 tabs, content switches per view, Logs is a tab (not a toggle).
- `cargo fmt` + `cargo clippy` clean.
- Visually consistent chrome across all four tabs; the hero never scrolls away or changes between tabs.
## Visual pass r3 amendment (2026-12-09 — owner feedback on live run)

Owner ran the tabs live and gave two directives; both are pre-approved —
implement without re-litigating.

### 1. Title bar split — stats move down

The server-stats string crammed into the title row (`idle · N req · … prompt ·
… cache · up …`) moves to its own row directly beneath the title row. The title
row keeps identity only: `● basalt-tui · <instance> — <url> — <model> [LIVE]`.
The new stats row is dim and right-aligned and must not clip at 100 columns
(graceful truncation, oldest segment dropped first). This fixes the truncation
observed at narrow window widths. Chrome becomes: title(1) + stats(1) + hero(3)
+ tabs(1) + content(Min 0) + footer(1).

### 2. Tab content must match the approved mockups

Visual source of truth (text-readable): gateway workspace `mockups/requests.html`,
`mockups/slots.html`, `mockups/hardware.html`, `mockups/logs.html` (+ `style.css`
for the palette/spacing vocabulary). Observed gaps in the live run and targets:

- **Requests** — currently a single table, top-aligned, dead space below. Target:
  recent-requests table plus "Last request" and "Session totals" panels;
  color-coded status pills (generating / done / queued); content fills the band.
- **Slots** — currently flat rows. Target: per-slot cards (slot name + status,
  fluid ctx meter, used/total tokens, generations, resident experts) plus a
  slot-summary panel (total ctx, tokens in use, active/idle/frozen counts). The
  card grid adapts to the live slot count (2 slots → 2 cards side by side, not a
  forced 2×2).
- **Hardware** — currently metric rows top-aligned inside an oversized panel.
  Target: full-width GPU detail panel, then CPU and Memory panels side by side,
  then the experts mosaic (existing experts-map widget kept). Bands sized so no
  panel carries internal dead space.
- **Logs** — currently a monochrome stream with minimal filter info. Target: a
  filter/status bar (current `/` filter, `w` warnings-only state, buffered line
  count) above a severity-colored stream (info / warn / error / debug / ok using
  the theme's dim/warn/bad/good colors).
- **Cross-cutting** — every tab's content fills the content band (Min(0)
  distribution, no top-aligned dead space); consistent 1-column gutters and
  padding via the existing `inner()` inset; spacing and alignment consistent
  across tabs.

## r5 header-polish amendment (2026-12-09 — owner live re-run)

Owner verdict after the visual pass: "looks better but not perfect; the sticky
header area looks way different [from the mockups]." r5 scope = sticky-header
chrome fidelity; the committed content bands stay (no rework). This refines the
r3 amendment: the chrome skeleton (title / stats / hero / tabs / content /
footer bands) stays, but the hero strip and tab bar compositions must now match
the mockup frame.

Visual reference (text-readable): gateway workspace `mockups/` — `style.css`
plus the four tab HTML files, each carrying the shared frame (title bar, hero
strip, tab bar, footer).

- **Sticky header, top → bottom:** title row (identity only) → stats row
  (server stats, dim, right-aligned — committed fix) → hero strip → tab bar.
- **Hero strip:** mockup tile composition — per tile: label, prominent value,
  sub-line, sparkline (DECODE / PREFILL / EXPERTS / GPU).
- **Tab bar:** mockup styling — active highlight; count/warning badges
  (e.g. Requests count, Logs warning) only where the data exists in state.
- **Footer:** keymap strip per the mockup.
- Spacing and alignment follow the mockup's consistent grid; the width smoke
  test (100×30 / 140×40) must keep passing with the polished header.

## r6 requests-tab amendment (2026-12-09 — owner live re-check)

Owner verdict after r5: title row good; polish each tab one by one, starting
with Requests. r6 scope = the Requests tab only (Slots/Hardware/Logs get their
own later rounds — do not touch them).

- **Full-height usage:** the requests content band uses the full available
  height — the table fills the band (more rows visible), not a short table
  floating in whitespace.
- **Scrolling:** when more requests are loaded than fit, the table scrolls
  (keyboard-driven, consistent with the app's freeze/refresh model) with a
  position indicator; keys documented in help and/or a section-header hint.
- **RAM cap:** cap the number of retained requests ("not load so much into
  RAM") — a sensible fixed cap (~500 entries); scrolling operates against the
  capped buffer.
- **Responsive columns:** columns currently disappear too early when width
  shrinks even though there is space. Use the available width; drop columns
  only when genuinely needed; column set per the mock.
- **Tab bar:** the Requests tab does not need a count badge — remove it (other
  tabs' badges stay as committed).

Visual reference: gateway workspace `mockups/requests.html` + `style.css`
(requests table composition, panels, status pills).

## r7 requests-tab fixes amendment (2026-12-09 — owner live re-check of r6)

Owner feedback after r6: the endpoint column went missing, and the request
count is still limited to 12 ("could be way higher"). r7 = two targeted
Requests-tab fixes; everything else from r6 stays.

- **Endpoint column back:** `RequestInfo.path` is still parsed but no longer
  displayed. Restore the endpoint column (after MODEL); columns ellipsize /
  drop gracefully at narrow tiers, but at the owner's width (inner >= 120)
  the full set including ENDPOINT must be visible.
- **History beyond one /metrics response:** the engine serves only the most
  recent ~12 requests per poll, and the TUI replaced the list each poll.
  Accumulate instead: merge each poll's requests into the retained buffer
  (dedupe by id, newest first, retain up to MAX_RETAINED_REQUESTS = 500). The
  full-height scrolling table then shows far more history, growing as
  requests accumulate.

## r8 slots-tab amendment (2026-12-09 — owner live re-check)

Owner verdict: Requests tab approved ("way better"); Slots tab next. Two
issues + directive:

- **Card size:** slot cards currently stretch to full height (the card band is
  `Min(0)` so it absorbs all leftover height). Match the mockup instead:
  compact, content-sized cards; the grid + summary panel stack in the content
  band with the leftover space breathing below rather than stretching cards.
- **Stable information:** card fields currently render conditionally, so rows
  pop in/out between polls — distracting. Every card gets a fixed row
  structure: all fields always rendered with placeholders ("—", "idle", "0")
  when a value is absent, so the layout never shifts.
- **Follow the mockup:** `mockups/slots.html` (+ `style.css`) is the visual
  reference for card composition (status, fluid ctx meter, used/total tokens,
  generations, resident experts) and the slot-summary panel; the grid adapts
  to the live slot count (2 slots → 2 cards, not a forced 2×2).

## r9 slots-tab fixes amendment (2026-12-09 — owner live re-check of r8)

Owner feedback on the live Slots tab (screenshot), four fixes — slots.rs only:

- **Status pill stability:** the IDLE/DECODING pill shifts position when the
  status text length changes (the pad math ignores the decorative spaces
  around the ctx label, and the pill span carries a trailing space). Render
  row 1 as a true two-column layout: ctx size left, status pill right-aligned
  flush to the card's inner right edge — fixed position regardless of status
  length.
- **Summary sticky at bottom:** the slot-summary panel currently sits directly
  below the card grid with whitespace beneath. Anchor it to the bottom of the
  content band instead: grid top, flexible middle whitespace, summary bottom.
- **Meter number labelled:** the bare percentage right of the ctx meter bar
  (ctx-used %) is unlabeled and truncates at the card edge. Remove it from the
  meter row (bar spans the full inner width) and fold it into the token row
  below with a proper label, e.g. `63K / 262K tok · 24% used`.
- **Gen right-aligned:** the `gen <accepted> <accept-%>` block must end flush
  at the card's inner right edge (same alignment discipline as the status
  pill); keep the placeholder (`gen 0`) when draft stats are unreported.

## r10 hardware-tab amendment (2026-12-09 — owner live re-check)

Owner verdict: Requests + Slots tabs approved; Hardware tab next. Three
directives:

- **Follow the mockup:** `mockups/hardware.html` (+ `style.css`) is the visual
  reference for the Hardware tab composition (full-width GPU panel, CPU +
  Memory side by side, experts mosaic).
- **No tab number:** the Hardware tab drops its count badge (matching the
  Requests treatment in r6).
- **Calm mosaic:** the experts-map mosaic's inactive cells are currently
  noisy orange on an orange block background. Inactive cells must be calm
  grey (like the owner's basalt-browser reference: a few grey shades for
  depth), with active/hot cells standing out in the accent palette; no orange
  block background.

## r11 hardware-tab amendment (2026-12-09 — owner live re-check of r10)

Owner verdict: the Hardware layout still does not fit the mockup; important
titles (e.g. the GPU name) and a lot of CPU/memory information are missing.
Directive: follow the mockup AND include the missing information.

**Mockup composition to match (hardware.html):**
- **GPU panel (full width):** head = GPU model name (e.g. "NVIDIA GeForce
  RTX 5080") + sub-line (architecture · driver · CUDA); labeled meter bars
  "GPU utilization — 78%" and "VRAM — 13.6 / 16.3 GiB — 83%"; stats grid
  Temp / Power (used/limit) / Core clock / Fan.
- **CPU panel:** head = "CPU — <model>" (e.g. Ryzen 9 5900X) + sub "<n>
  cores"; utilization meter bar; stats Temp / Power / Clock.
- **Memory panel:** head = "Memory — <capacity> <type>" (e.g. 32 GiB DDR4) +
  sub "host RAM"; used meter bar AND swap meter bar; stats ram-experts /
  engine RSS.
- **Experts in VRAM panel (full width):** head = "Experts in VRAM" + sub
  "<resident> / <total> resident · <pct>% · looked up <age>"; mosaic (keep
  r10 calm-grey states) + legend.

**Diagnosed gaps (verified in code):** panel titles are generic ("GPU"/
"CPU"/"Memory") with no model names; GpuInfo lacks a name and fan field;
content rows are a flat metric list (label | ramp | value) instead of the
mockup's head + labeled meters + stats grid; CPU temp/power/clock, swap,
ram-experts and engine RSS are not rendered.

**Rules:** check the live engine `/metrics` (curl on the node) to enumerate
which fields actually exist; parse whatever the engine reports into state
(extend GpuInfo/Instance + api parsing as needed); render available fields;
use placeholders ("—"/"n/a") for unreported ones so rows never drop (same
discipline as r8/r9). Keep r10's approved elements (calm-grey mosaic,
badge-free tab bar).

## r12 logs-tab amendment (2026-12-09 — owner: let's do the logs tab)

Owner directive: the Logs tab needs a border and alignment based on the
mockup.

**Mockup composition to match (logs.html + style.css `.loglist`/`.logline`):**
- The log stream is a BORDERED panel (1px line border + panel background),
  not a bare stream — the current implementation has no border.
- Aligned columns per `.logline`: fixed timestamp column (dim) | fixed
  severity column (fixed char width; severity colors: info=accent2,
  warn=warn, error=bad, debug=dim, ok=good) | message filling the rest
  (ellipsis at the edge). Per-line inner padding; subtle zebra striping on
  even rows is optional.
- Filter/status bar (logbar) per the mockup: filter text left, buffered
  count, warnings-only toggle RIGHT-aligned.
- The current extra `src` column is not in the mockup — fold the source
  into the message (dim prefix) to match the 3-column structure.

**Rules:** keep the existing filter/warnings-only behavior + severity
colors; the stream flexes and fills the band (newest last); chrome and the
approved Requests/Slots/Hardware work stay untouched.

## r13 amendment — logs scroll + hardware data fixes (2026-12-10 — owner live re-check)

Owner feedback (screenshot + notes):

**Logs:** show a scroll indicator and enable scrolling.
- Mirror the requests-tab scroll pattern (r6): scroll offset in App state,
  Up/Down (1 line), PageUp/PageDown (10 lines), Home/End (jump), clamped;
  position indicator in the panel title (e.g. `LOGS — 1–40 of 148 · ↑/↓
  scroll`); scroll keys documented in the help overlay + logs footer.

**Hardware** (live /metrics field scan verified the data facts below):
- **Bars:** the meter bars are too small and overflow the panel borders —
  use the same bar style as the Slots tab (`widgets::bar_str` bracketed
  fluid bar), sized to the inner width (no overflow past borders).
- **Memory:** remove the duplicated "Memory —" head label (panel title
  already says Memory) and the "host RAM" sub-line; keep the capacity info.
- **Swap:** top-level `swap` in /metrics is currently null, so swap shows
  n/a — make it resolve: engine field first, fall back to host
  /proc/meminfo (SwapTotal/SwapFree) so the swap meter + value show real
  numbers.
- **GPU:** no GPU arch field exists in /metrics — remove the unresolvable
  "n/a" arch segment (sub-line = resolved segments only, e.g. "driver … ·
  CUDA …"). General policy: unresolvable → remove, don't show "n/a".
- **CPU:** no cpu temp/power/clock fields exist in /metrics (temp 3°C is
  currently wrong) — remove those unresolvable stats; keep the head
  (name + cores resolve from hardware_static) and the utilization meter
  only if its source resolves.
- **Experts legend:** the dot markers are too small — use bigger legend
  glyphs (e.g. ● / ◉), keeping the state hues.

## r14 amendment — CPU temp source (2026-12-10 — owner live re-check)

Owner: "CPU temp is still at 1-3 °C, not fixed. Visually inspecting I
have the feeling the temp shows also the utilization instead." Confirmed:
`/metrics` reports `hardware.cpu_ccd` as per-CCD UTILIZATION (e.g.
[59.6, 55.2]) and has NO CPU temperature field; the r13 code took
`cpu_ccd.max()` as the Temp stat, so an idle CPU showed 1-3% utilization
as "°C".

Fix: CPU package temperature now resolves from the host hwmon
(`/sys/class/hwmon`, preferring k10temp / coretemp, millidegrees -> °C)
via a new `cpu_temp` field — engine `cpu_temp` field first if the engine
ever reports one, else the hwmon fallback; the stat drops gracefully when
no sensor resolves (no `n/a`, per the r13 policy). `cpu_ccd` stays as
per-CCD utilization data (no longer mislabeled as temperature).

## r15 amendment — Header/chrome cleanup (2026-12-10 — owner live re-check, screenshot)

Owner reviewed the header (title bar + stats row + hero strip) and requested
cleanup. Scope: HEADER CHROME ONLY — title bar, stats row, the four hero
tiles. Tab content, footer keymap, and the committed r13/r14 work are
unchanged.

### 1. Title bar — `[LIVE]` instead of the status dot
The right corner currently ends with a coloured status dot. Replace the dot
with bracketed state text `[LIVE]` (colour-coded by ConnState: Live =
good/green, etc.), reusing the existing `conn_label` wording. The endpoint
URL stays to its left: `http://127.0.0.1:8080 [LIVE]`. Reserve width for
`[LIVE]` so it never clips (the dot reserved " <dot>"; now reserve the
bracketed label).

### 2. DECODE tile
- Remove the `pinned` tag (the `Some("pinned")` tag arg -> `None`).
- Make the tok/s value visually larger/more prominent: render the value in
  bold + accent (good/primary) so it dominates the label/unit (TUI "larger"
  = more visual weight, not literal font size). Label/unit stay dim.
- The activity sub-line (`idle`/`generating`) must change colour by state:
  generating/active = good/green (or accent), idle = dim. The sub is
  currently a plain string; style it conditionally on `live_state`.

### 3. PREFILL tile
- Make the tok/s value visually larger/more prominent (same as DECODE:
  bold + accent, label/unit dim).
- Remove the `last: {model}` sub-line — the model name is not needed here
  (sub -> empty/None; the tile keeps label + value + unit + sparkline).

### 4. EXPERTS tile
- Show the AMOUNT of experts, not just the VRAM percentage. The state already
  carries `expert_resident` / `expert_total`. Render the value as the count
  (e.g. `28/30`, unit `experts`); keep the VRAM % + PCIe/RAM split as the
  sub-line. (Resolves the owner's "collides with Experts?" — Experts owns
  the count + distribution.)

### 5. GPU tile
- Add VRAM info (the GPU tile currently shows only temp + power/util). The
  state carries `gpus[0].mem_used` / `mem_total`. Surface VRAM (e.g. a
  segment `13.6/16.3 GiB` in the sub). With Experts now owning the count,
  the GPU tile owns the hardware VRAM — no collision.

### 6. Stats row (right info bar)
- Remove the `idle`/`generating` state prefix from the stats row — the
  activity state now lives (colour-coded) on the DECODE tile, so repeating
  it in the totals row is redundant. The row keeps the lifetime totals only
  (`N req · N prompt · N cache · up …`), right-aligned, dim. The `[FROZEN]`
  marker and transient status/detail priority still apply.

### Acceptance
- `cargo fmt --check`, `cargo clippy --all-targets -- -D warnings`, full
  `cargo test` green; render tests updated for the new header (title
  `[LIVE]`, DECODE no-pinned + coloured activity sub, PREFILL no-model sub,
  EXPERTS count value, GPU VRAM, stats row without the state prefix); keep
  width-smoke coverage.
- Commit per logical change on `feature/tab-structure`; NO merge, NO push.
