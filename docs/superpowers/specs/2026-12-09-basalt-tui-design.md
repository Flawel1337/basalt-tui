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
