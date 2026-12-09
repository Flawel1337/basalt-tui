# basalt-tui — GitHub publish design

Date: 2026-12-09
Status: approved by owner (design conversation 2026-12-09)

## Goal

Prepare `~/Projects/basalt-tui` for publication as a public GitHub repository with the
standard fork → branch → PR contribution model.

## Approved decisions

- Version: **0.14.0** (aligns the public version with the internal v7–v14 iteration
  history; 0.x = pre-stable)
- License: **MIT**
- Docs: keep the design spec as `docs/design.md`; drop the 9 iteration plans
  (they survive in git history)
- CI: yes — fmt + clippy + test on push/PR
- README: build-from-source guide + screenshots; **no** badges, **no** releases
  section (releases will follow later)
- Contribution model: fork → branch → PR (documented in README + CONTRIBUTING.md)

## Versioning scheme (going forward)

- Bump `Cargo.toml` at the time of the change, not batched at release time
- 0.x convention: minor (0.15.0) = new feature or breaking change; patch (0.14.1) = fix
- Git tags (`v0.14.0`) cut when a release is actually published; tagging does not
  require a CHANGELOG or README change
- Internal iteration numbering continues to map: v15 → 0.15.0

## Repo & visibility

- Create public repo `Flawel1337/basalt-tui` via `gh` (authenticated on the CachyOS node)
- Push `main` with full history
- Description: "Terminal dashboard for Basalt inference servers"
- Topics: `rust`, `tui`, `ratatui`, `terminal`, `monitoring`, `llm`

## Docs & content changes

1. `docs/superpowers/specs/2026-12-09-basalt-tui-design.md` → `docs/design.md`
   (`git mv`, content preserved as the contributor-facing design doc)
2. Delete `docs/superpowers/plans/` (9 files, v7–v14)
3. `docs/screenshots/overview-idle.png` + `docs/screenshots/overview-generating.png` —
   copy the owner's two TUI screenshots from the gateway-staged inbound files:
   `input-image---ef79a9e1-322e-4e37-8143-a3385451114f.png` = idle state →
   `overview-idle.png`; `input-image---027cff15-9cb5-4c8f-bc08-4af89d0c09ff.png` =
   generating state → `overview-generating.png`
4. New `README.md` (structure below)
5. New `CONTRIBUTING.md` (~30 lines): fork → branch → PR flow, dev setup,
   `cargo test`/`fmt`/`clippy` expectations, what is welcome
6. New `LICENSE` (MIT)
7. `.github/workflows/ci.yml`: `cargo fmt --check`, `cargo clippy`, `cargo test`
   on push + pull_request
8. `Cargo.toml`: `version = "0.14.0"`, add `license = "MIT"` and
   `repository = "https://github.com/Flawel1337/basalt-tui"`

## README structure

- Title + one-line pitch + both screenshots
- Features: multi-instance monitoring, live decode/prefill tok/s with sparklines,
  experts map, slots/hardware/logs views, light server actions (unload/load, evict
  cache), themes
- Build from source: Rust 1.85+ (edition 2024); `git clone` → `cargo build --release`
  → binary at `target/release/basalt-tui`; `cargo run` for dev, `cargo test` for the suite
- Configuration: `~/.config/basalt-tui/config.toml` example; key forms `file:PATH` /
  `env:NAME` / literal; CLI flags `--url`, `--key-file`, `--interval`, `--config`
- Keybindings table: seeded from the design spec (Tab instance, u model, x evict,
  b browser, Space freeze, r refresh, t theme, l logs, / filter, ? help, quit) but
  **verified against the actual key handling in `src/main.rs` + the footer/help code
  before writing** — the spec list predates v14.x fixes (e.g. Ctrl+C quit)
- Contributing: short fork → PR section linking to CONTRIBUTING.md

## Out of scope

- Release packaging, badges, CHANGELOG, release automation (owner: "releases will follow")
- Any code behavior changes — this is publication prep only

## Execution order & verification

1. Restructure docs (git mv spec, rm plans, add screenshots)
2. Version + metadata (Cargo.toml) — dedicated `chore: set version 0.14.0` commit
3. README + LICENSE + CONTRIBUTING + CI
4. `cargo build && cargo test` green on the node
5. Commit in logical steps → create repo + push
6. Verify the public page renders (README images resolve, license shown)
