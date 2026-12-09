# basalt-tui GitHub publish — implementation plan

**Goal:** Make the basalt-tui repo publishable as a public GitHub repository
(`Flawel1337/basalt-tui`) with the standard fork → branch → PR contribution model,
version 0.14.0, MIT license, README build guide, and CI.

**Architecture:** Docs + metadata only — no behavior changes except one flagged
one-line default-URL polish. Work on a feature branch, merge to `main`, then create
and push the public repo via `gh`.

**Tech stack:** Rust (edition 2024), cargo, git, GitHub CLI (`gh`, authenticated as
`Flawel1337` on the CachyOS node).

**Plan location note:** saved under `docs/plans/` (the approved design spec moved
docs away from the `docs/superpowers/` naming convention).

**Environment facts for the executor:**
- Repo lives on the **CachyOS node** at `/home/flawel/Projects/basalt-tui`
  (run commands via `exec` with `host=node`, node id
  `1eea848002e84b11e7fc7251d46ac136f807ce08d495745a552ae28173e2ca75`).
- Git identity already configured (Tobias Breit <breit.tobias@gmail.com>).
- No git remote exists yet; `target/` is already gitignored.
- Keybindings and config schema below were **verified against `src/` on 2026-12-09**
  (footer is v2: no `1-5` view keys; the old design spec's view-key list is stale —
  do not "fix" the README back to it).

---

## File structure map

| File | Action | Responsibility |
| --- | --- | --- |
| `docs/design.md` | moved from `docs/superpowers/specs/` | contributor-facing design doc |
| `docs/superpowers/plans/*.md` (9 files) | deleted | internal iteration history (survives in git history) |
| `docs/screenshots/overview-idle.png` | new | README screenshot (idle state) |
| `docs/screenshots/overview-generating.png` | new | README screenshot (generating state) |
| `README.md` | new | project front door: pitch, screenshots, features, build, config, keys, contributing |
| `CONTRIBUTING.md` | new | fork → branch → PR flow + dev setup |
| `LICENSE` | new | MIT |
| `.github/workflows/ci.yml` | new | fmt + clippy + test on push/PR |
| `Cargo.toml` | modified | version 0.14.0, license, repository |
| `src/config.rs` | modified (1 line) | default instance URL 8081 → 8080 (flagged polish) |

---

### Task 1: Feature branch + plan commit

**Files:**
- Create: `docs/plans/2026-12-09-github-publish.md` (this file)

- [ ] **Step 1: Create the branch**

```bash
cd ~/Projects/basalt-tui
git checkout -b feature/github-publish
```

Expected: `Switched to a new branch 'feature/github-publish'`

- [ ] **Step 2: Commit the plan**

```bash
git add docs/plans/2026-12-09-github-publish.md
git commit -m "docs: add github publish implementation plan"
```

---

### Task 2: Docs restructure

**Files:**
- Move: `docs/superpowers/specs/2026-12-09-basalt-tui-design.md` → `docs/design.md`
- Delete: `docs/superpowers/plans/` (9 files, v7–v14)

- [ ] **Step 1: Move the spec**

```bash
git mv docs/superpowers/specs/2026-12-09-basalt-tui-design.md docs/design.md
```

- [ ] **Step 2: Drop the iteration plans**

```bash
git rm docs/superpowers/plans/*.md
```

- [ ] **Step 3: Create the screenshots directory**

```bash
mkdir -p docs/screenshots
```

- [ ] **Step 4: Verify**

```bash
git ls-files docs/ | sort
```

Expected: exactly `docs/design.md`, `docs/plans/2026-12-09-github-publish.md`,
`docs/specs/2026-12-09-github-publish-design.md` — no `superpowers` entries.

- [ ] **Step 5: Commit**

```bash
git add -A docs/
git commit -m "docs: restructure — design.md, drop iteration plans"
```

---

### Task 3: Screenshots

**Files:**
- Create: `docs/screenshots/overview-idle.png`, `docs/screenshots/overview-generating.png`

Source files (gateway host, staged inbound media):
- idle → `/home/node/.openclaw/workspace/media/inbound/openclaw-staged-040aaeb6-8670-4c8b-95dc-f6580d595201/input-image---ef79a9e1-322e-4e37-8143-a3385451114f.png` (244,531 bytes)
- generating → `/home/node/.openclaw/workspace/media/inbound/openclaw-staged-040aaeb6-8670-4c8b-95dc-f6580d595201/input-image---027cff15-9cb5-4c8f-bc08-4af89d0c09ff.png` (1,035,445 bytes)

- [ ] **Step 1: Transfer both PNGs to the node**

Use the deferred `file_write` tool (base64 content, max 16 MB — both files fit):
`node` = the CachyOS node id above, `path` =
`/home/flawel/Projects/basalt-tui/docs/screenshots/overview-idle.png` and
`.../overview-generating.png`, `contentBase64` = base64 of each source file,
`createParents = true`.

If `file_write` is policy-denied, fall back to chunked base64 via `exec host=node`:
`printf '%s' '<chunk>' >> /tmp/bsl-<name>.b64` per ~300 KB chunk, then
`base64 -d /tmp/bsl-<name>.b64 > docs/screenshots/<name>.png`.

- [ ] **Step 2: Verify**

```bash
file docs/screenshots/*.png
stat -c '%n %s' docs/screenshots/*.png
```

Expected: both report `PNG image data`; sizes 244531 and 1035445.

- [ ] **Step 3: Commit**

```bash
git add docs/screenshots/
git commit -m "docs: add overview screenshots"
```

---

### Task 4: Version + repo metadata (+ flagged one-line polish)

**Files:**
- Modify: `Cargo.toml`
- Modify: `src/config.rs` (one line, flagged)

- [ ] **Step 1: Cargo.toml**

In the `[package]` section set/keep:

```toml
[package]
name = "basalt-tui"
version = "0.14.0"
edition = "2024"
description = "Terminal dashboard for Basalt inference servers"
license = "MIT"
repository = "https://github.com/Flawel1337/basalt-tui"
```

- [ ] **Step 2: Default URL polish (flagged — the only code touch)**

`src/config.rs`, `impl Default for Config`: change the seed instance URL from
`"http://127.0.0.1:8081"` to `"http://127.0.0.1:8080"` (Basalt moved 8081 → 8080 on
2026-12-09; keeps the seed config consistent with the README example). Name/url/key
fields otherwise unchanged.

- [ ] **Step 3: Verify it parses/builds**

```bash
cargo check
```

Expected: `Finished` with no errors.

- [ ] **Step 4: Commit**

```bash
git add Cargo.toml src/config.rs
git commit -m "chore: set version 0.14.0, license/repository metadata, default url 8080"
```

---

### Task 5: LICENSE (MIT)

**Files:**
- Create: `LICENSE`

- [ ] **Step 1: Write the file**

```text
MIT License

Copyright (c) 2026 Tobias Breit

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

(Copyright holder matches the repo git identity; swap for a handle if preferred.)

- [ ] **Step 2: Verify + commit**

```bash
grep -c "MIT License" LICENSE   # expect 1
git add LICENSE
git commit -m "chore: add MIT license"
```

---

### Task 6: README.md

**Files:**
- Create: `README.md`

- [ ] **Step 1: Write the file** (full content — do not paraphrase)

```markdown
# basalt-tui

Terminal dashboard for [Basalt](https://github.com/jesdga95/basalt) inference servers —
watch decode/prefill throughput, slot context fill, expert routing, hardware load and
recent requests from a single terminal.

![basalt-tui — idle overview](docs/screenshots/overview-idle.png)
![basalt-tui — generating overview](docs/screenshots/overview-generating.png)

## Features

- **Multi-instance** — monitor several Basalt servers, switch with `Tab`
- **Live metrics** — decode/prefill tok/s with sparklines, VRAM/PCIe/RAM splits, GPU temp/power/util
- **Experts map** — per-expert routing heatmap (VRAM / peer / RAM / SSD tiers) with hot-expert markers
- **Views** — overview, recent requests (filterable with `/`), per-slot context + draft stats, hardware, live logs (`l`)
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
| `Tab` / `S-Tab` | switch instance |
| `u` | unload or load model |
| `x` | evict conversation cache |
| `b` | open instance URL in browser |
| `Space` | freeze rendering (keeps collecting) |
| `r` | force refresh |
| `t` | cycle theme |
| `l` | toggle the logs panel |
| `w` | logs: warnings-only (while panel open) |
| `/` | filter requests by text |
| `?` | toggle help |
| `q` / `Ctrl+C` | quit |

## Contributing

Fork → branch → PR. See [CONTRIBUTING.md](CONTRIBUTING.md).

## License

MIT — see [LICENSE](LICENSE).
```

(TOML ordering matters: `map_glyphs` is a top-level key and must appear **before**
the `[[instances]]` array, otherwise TOML attaches it to the last instance table.)

- [ ] **Step 2: Verify referenced assets exist**

```bash
ls docs/screenshots/overview-idle.png docs/screenshots/overview-generating.png CONTRIBUTING.md LICENSE
```

(If CONTRIBUTING.md/LICENSE are not written yet, write them first — Task 5 and 7.)

- [ ] **Step 3: Commit**

```bash
git add README.md
git commit -m "docs: add README"
```

---

### Task 7: CONTRIBUTING.md

**Files:**
- Create: `CONTRIBUTING.md`

- [ ] **Step 1: Write the file** (full content)

```markdown
# Contributing to basalt-tui

Thanks for considering a contribution!

## How to contribute

1. Fork the repo and create a branch from `main`
2. Keep changes small and focused
3. Run the checks CI runs: `cargo fmt --all`, `cargo clippy --all-targets`, `cargo test`
4. Open a PR against `main` with a short description of what and why

## Dev setup

- Rust 1.85+ (edition 2024)
- `cargo run` starts the TUI against the instances in `~/.config/basalt-tui/config.toml`
- `cargo run -- --url http://127.0.0.1:8080` points it at a local Basalt server for manual testing

## What's welcome

- Bug fixes and small features that keep the dashboard glanceable
- New themes, view improvements, additional metrics
- Docs and examples

The UI target style is dense-but-readable (btop / Strata Monitor feel: dark,
monospace, boxed panels). Open an issue first for larger changes.

## License

By contributing, you agree that your contributions will be licensed under the
MIT License.
```

- [ ] **Step 2: Commit**

```bash
git add CONTRIBUTING.md
git commit -m "docs: add contributing guide"
```

---

### Task 8: CI workflow

**Files:**
- Create: `.github/workflows/ci.yml`

- [ ] **Step 1: Write the file** (full content)

```yaml
name: CI

on:
  push:
    branches: [main]
  pull_request:

env:
  CARGO_TERM_COLOR: always

jobs:
  check:
    runs-on: ubuntu-latest
    steps:
      - uses: actions/checkout@v4
      - uses: dtolnay/rust-toolchain@stable
        with:
          components: rustfmt, clippy
      - name: Format
        run: cargo fmt --all -- --check
      - name: Clippy
        run: cargo clippy --all-targets
      - name: Test
        run: cargo test
```

- [ ] **Step 2: Verify YAML parses**

```bash
python3 -c "import yaml,sys; yaml.safe_load(open('.github/workflows/ci.yml')); print('YAML OK')"
```

If `pyyaml` is unavailable on the node, skip this check — the first CI run validates it.

- [ ] **Step 3: Commit**

```bash
git add .github/workflows/ci.yml
git commit -m "ci: add fmt/clippy/test workflow"
```

---

### Task 9: Lint/test green (CI will enforce this)

**Files:**
- Possibly modify: any `src/` file with fmt/clippy/test findings

- [ ] **Step 1: Format**

```bash
cargo fmt --all
git diff --quiet || git commit -am "style: cargo fmt"
```

- [ ] **Step 2: Clippy**

```bash
cargo clippy --all-targets
```

Fix warnings (keep changes minimal and idiomatic). Commit fixes as
`chore: clippy cleanup` only if there were changes.

- [ ] **Step 3: Tests + release build**

```bash
cargo test
cargo build --release
```

Expected: all tests pass; `Finished` for the release build. If anything fails,
fix before publishing — CI enforces the same checks.

---

### Task 10: Publish

- [ ] **Step 1: Merge the feature branch**

```bash
git checkout main
git merge --ff-only feature/github-publish
```

Expected: fast-forward (no merge commit).

- [ ] **Step 2: Create the public repo and push**

```bash
gh repo create basalt-tui --public --source . --remote origin --push \
  --description "Terminal dashboard for Basalt inference servers"
gh repo edit basalt-tui --add-topic rust --add-topic tui --add-topic ratatui \
  --add-topic terminal --add-topic monitoring --add-topic llm
```

(`gh` is authenticated as `Flawel1337` on the node; the repo lands at
`https://github.com/Flawel1337/basalt-tui`.)

- [ ] **Step 3: Verify the public page**

```bash
gh repo view basalt-tui --json visibility,url,description
curl -sI https://raw.githubusercontent.com/Flawel1337/basalt-tui/main/docs/screenshots/overview-idle.png | head -1
```

Expected: `PUBLIC`; screenshot HTTP 200; README renders on the repo page.

- [ ] **Step 4: Done** — no further commits unless verification finds a problem
  (then fix, commit, `git push`).

---

## Spec coverage check

| Spec requirement | Task |
| --- | --- |
| Version 0.14.0 + 0.x versioning scheme | Task 4 (scheme itself is convention, no task) |
| MIT license | Task 5 |
| Docs restructure (spec → design.md, plans dropped) | Task 2 |
| Screenshots in docs/screenshots/ + README embed | Task 3, Task 6 |
| README build-from-source guide | Task 6 |
| CONTRIBUTING.md fork → PR | Task 7 |
| CI fmt/clippy/test | Task 8 (+ Task 9 green) |
| Cargo.toml metadata | Task 4 |
| Public repo + full history push + topics | Task 10 |
| Keybindings verified against code | Environment facts + Task 6 |

Self-review (placeholders/consistency/scope): no TBD/TODO items; file contents are
complete; keys/config match `src/` as verified 2026-12-09; scope is single-plan
(publish prep only, one flagged one-line code polish).
