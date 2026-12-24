# Agent Instructions — zellij-vertical-tabs fork

Fork of [`cfal/zellij-vertical-tabs`](https://github.com/cfal/zellij-vertical-tabs)
with the `show_panes` feature (panes listed under the active tab) merged from
`kjaymiller/zellij-vertical-tabs-and-panes`, plus upstream PR #4 (activity rows).

## Remotes

| Remote       | Repo                                                       |
| ------------ | ---------------------------------------------------------- |
| `origin`     | `tobiashochguertel/zellij-vertical-tabs` (the fork)        |
| `upstream`   | `cfal/zellij-vertical-tabs`                                |
| `kjaymiller` | `kjaymiller/zellij-vertical-tabs-and-panes` (stale source) |

## Branch pattern

- **`master`** — integration branch: upstream `master` + merged feature
  branches. Never commit feature work directly to `master`.
- **`feature/<name>`** — one branch per feature, branched from `master`.
  Merge back into `master` with `--no-ff` when it builds and looks right.
- A feature branch is also the vehicle for an upstream PR later — keep it
  focused on one logical change so `cfal` can review it in isolation.
- **`pr-<n>-<desc>`** — branches fetched from upstream PRs
  (`git fetch upstream refs/pull/<n>/head:pr-<n>-<desc>`) for review or
  integration into `master`.

## Sync with upstream

```bash
git fetch upstream
git checkout master && git merge upstream/master
```

Resolve conflicts by keeping both feature sets (this fork's changes are
additive). Feature branches are rebased/merged as needed when upstream moves.

## Build & test (mise)

Tools and tasks live in `mise.toml`. The wasm target is pinned in
`.cargo/config.toml` (`wasm32-wasip1`).

```bash
mise install          # rust toolchain (via rustup in ~/.cargo)
mise run setup        # once per toolchain: adds wasm32-wasip1 target
mise run build        # cargo build --release -> target/wasm32-wasip1/release/*.wasm
mise run install      # copies the wasm into ~/.config/zellij/plugins (+ legacy alias)
mise run try          # installs + launches zellij with the left-sidebar layout
```

Note: the Homebrew `rust`/`rustup` formulae are forbidden on this machine —
they shadow the rustup proxies and ship no wasm std. Use the mise/rustup
toolchain only.

## Permissions

The plugin needs `ReadApplicationState` and `ChangeApplicationState` —
zellij prompts on first run; focus the plugin pane and press `y`.
