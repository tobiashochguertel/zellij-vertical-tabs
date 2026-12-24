# Agent Instructions — zellij-vertical-tabs

A zellij plugin that renders tabs as a vertical sidebar (left or right).
Rust, compiles to `wasm32-wasip1`.

## Build & test (mise)

Tools and tasks live in `mise.toml`. The wasm target is pinned in
`.cargo/config.toml`.

```bash
mise install          # rust toolchain (rustup proxies in ~/.cargo)
mise run setup        # once per toolchain: rustup target add wasm32-wasip1
mise run build        # cargo build --release -> target/wasm32-wasip1/release/*.wasm
mise run install      # copies the wasm into ~/.config/zellij/plugins
mise run try          # installs + launches zellij with the left-sidebar layout
```

Equivalent Makefile targets (`make build`, `make install`) also exist;
the mise tasks are the documented path.

## Contributing

- One logical change per branch — name feature branches `feature/<name>`,
  branched from the default branch.
- Example layouts live in `examples/`; keep them working when adding
  config options, and document new options in `README.md`.
- The plugin needs `ReadApplicationState` and `ChangeApplicationState`
  permissions — zellij prompts on first run; focus the plugin pane and
  press `y`.
