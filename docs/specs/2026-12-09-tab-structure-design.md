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