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
mise run test         # unit + integration tests (host target)
mise run coverage     # coverage summary via cargo-llvm-cov
mise run e2e          # e2e: real zellij session in tmux driving the built wasm
mise run merge <br>   # merge a feature branch into main (--no-ff) and switch back
```

Equivalent Makefile targets (`make build`, `make install`) also exist;
the mise tasks are the documented path.

### Task scripts convention

Task bodies live as executable scripts in `scripts/` — `mise.toml` only
wires descriptions, dependencies and arguments to them:

- **Simple tasks** → POSIX shell: `scripts/<task>.sh` (`#!/bin/sh`, `set -e`).
- **Anything non-trivial** (parsing, HTTP, structured data) → a single-file
  script instead of growing shell:
  - Python via `uv` + PEP 723 inline metadata (`#!/usr/bin/env -S uv run` shebang), or
  - TypeScript via `bun` (`#!/usr/bin/env bun` shebang).
- Fixtures used by tests/scripts live in `tests/fixtures/` and are checked in —
  never read the user's real `~/.config/zellij` or `~/.tmux.conf`.

## Contributing

- **Branch first, then merge.** Every change lands on a `feature/<name>`
  branch first and reaches the default branch only via `--no-ff` merge.
  Never commit work directly to the default branch — not even "small"
  fixes; a fix to a feature's files belongs on that feature's branch
  (then merge back).
- One logical change per branch — name feature branches `feature/<name>`,
  branched from the default branch.
- **Branches map to work items (issues), not to files or layers.** A
  branch is `feature/<the-change>`, never "the branch that owns this
  file". If a task requires touching files another feature introduced,
  it still belongs entirely on the task's own branch — never split one
  task's work across branches by file/layer.
- Example layouts live in `examples/`; keep them working when adding
  config options, and document new options in `README.md`.
- The plugin needs `ReadApplicationState` and `ChangeApplicationState`
  permissions — zellij prompts on first run; focus the plugin pane and
  press `y`.
