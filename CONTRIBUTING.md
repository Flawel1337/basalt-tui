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
