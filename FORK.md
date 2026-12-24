# Fork maintenance notes (not for upstream)

Fork of [`cfal/zellij-vertical-tabs`](https://github.com/cfal/zellij-vertical-tabs)
with `show_panes` merged from `kjaymiller/zellij-vertical-tabs-and-panes`,
plus upstream PR #4 (activity rows).

## Remotes

| Remote       | Repo                                                       |
| ------------ | ---------------------------------------------------------- |
| `origin`     | `tobiashochguertel/zellij-vertical-tabs` (the fork)        |
| `upstream`   | `cfal/zellij-vertical-tabs`                                |
| `kjaymiller` | `kjaymiller/zellij-vertical-tabs-and-panes` (stale source) |

## Branch model

- `main` — integration branch: `upstream/master` + merged feature
  branches. No direct feature commits.
- `feature/<name>` — one feature per branch, **branched from
  `upstream/master`** so each is a clean upstream-PR candidate. Merge into
  `main` with `--no-ff`.
- `pr-<n>-<desc>` — fetched upstream PR heads
  (`git fetch upstream refs/pull/<n>/head:pr-<n>-<desc>`).

## Sync with upstream

```bash
git fetch upstream
git checkout main && git merge upstream/master
```

Fork changes are additive; resolve conflicts by keeping both feature sets.

## Local toolchain caveat

Homebrew `rust`/`rustup` formulae are **forbidden** on this machine (see
`HOMEBREW_FORBIDDEN_FORMULAE` in `/etc/homebrew/brew.env`): they shadow the
`~/.cargo/bin` rustup proxies and ship no `wasm32-wasip1` std. Always build
with the mise/rustup toolchain.
