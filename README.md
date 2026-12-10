# basalt-tui

Terminal dashboard for [Basalt](https://github.com/jesdga95/basalt) inference servers —
a pinned hero strip (decode/prefill throughput, expert VRAM, GPU load) sits above four
tabs: Requests, Slots, Hardware and Logs, all from a single terminal.

![Requests tab](docs/screenshots/requests.png)
![Slots tab](docs/screenshots/slots.png)
![Hardware tab](docs/screenshots/hardware.png)
![Logs tab](docs/screenshots/logs.png)

*Four tabs under the pinned hero — Requests (recent calls), Slots (per-slot KV context + draft stats), Hardware (GPU/CPU/memory + expert routing), Logs (live engine stream). Switch with `1`–`4`.*

## Features

- **Multi-instance** — monitor several Basalt servers, switch with `Tab`
- **Live metrics** — decode/prefill tok/s with sparklines, VRAM/PCIe/RAM splits, GPU temp/power/util
- **Experts map** — per-expert routing heatmap (VRAM / peer / RAM / SSD tiers) with hot-expert markers
- **Four tabs** — Requests (recent, filterable with `/`), Slots (per-slot context + draft stats), Hardware (GPU/CPU/memory + expert routing), Logs (live stream, `w` for warnings-only)
- **Light actions** — unload/load model (`u`), evict conversation cache (`x`), open the instance URL in a browser (`b`)
- **Themes** — cycle palettes with `t` (dark strata-green default plus alternates)

## Build from source

Requires Rust 1.85+ (edition 2024).

```bash
git clone https://github.com/Flawel1337/basalt-tui.git
cd basalt-tui
cargo build --release
# binary: target/release/basalt-tui
```

Development loop:

```bash
cargo run                                       # run against configured instances
cargo test                                      # unit + render tests
cargo fmt --all && cargo clippy --all-targets   # what CI checks
```

## Configuration

Config lives at `~/.config/basalt-tui/config.toml`:

```toml
map_glyphs = "hex"   # "hex" (default) or "blocks"

[[instances]]
name = "desktop"
url = "http://127.0.0.1:8080"
key = "file:~/.config/basalt/api-key"   # file:PATH, env:NAME, or a literal
```

API keys are never printed. CLI overrides:

| Flag | Meaning |
| --- | --- |
| `--url` | monitor a single URL instead of the config |
| `--key-file` | path to an API key file |
| `--interval` | poll interval in seconds (active instance) |
| `--config` | alternate config path |

## Keys

| Key | Action |
| --- | --- |
| `1`–`4` | switch tabs (Requests / Slots / Hardware / Logs) |
| `Tab` / `S-Tab` | switch instance |
| `↑` `↓` · `PgUp` `PgDn` · `Home` `End` | scroll the active tab (requests, logs) |
| `u` | unload or load model |
| `x` | evict conversation cache |
| `b` | open instance URL in browser |
| `Space` | freeze rendering (keeps collecting) |
| `r` | force refresh |
| `t` | cycle theme |
| `/` | filter by text (active tab) |
| `w` | logs: warnings-only (on the Logs tab) |
| `?` | toggle help |
| `q` / `Ctrl+C` | quit |
