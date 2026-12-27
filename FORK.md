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

## Branch model — everything is upstream-bound

There are **no "fork-internal" branches**: every `feature/*` branch is
meant to become an upstream PR eventually. The only distinction is
*sequencing* — where a branch sits in the merge queue:

- `main` — integration branch: `upstream/master` + merged feature
  branches. No direct feature commits (GitHub branch protection requires
  PRs; repo allows merge commits only).
- `feature/<name>` — one work item per branch (named for the issue, not
  the files it touches):
  - **Independent work** → branched from `upstream/master`, a clean
    upstream-PR candidate from day one (e.g. `show-panes`, `mise-tasks`).
  - **Work depending on unmerged features** → stacked on `main` (or on
    the branch it depends on). Its diff vs `upstream/master` includes the
    stack below it — that self-heals as the lower PRs merge upstream.
- `pr-<n>-<desc>` — fetched upstream PR heads
  (`git fetch upstream refs/pull/<n>/head:pr-<n>-<desc>`).

### Upstream PR queue (order matters)

1. `feature/show-panes`, `feature/mise-tasks` — open first, both are
   already clean diffs vs `upstream/master`.
2. `feature/branch-guardrails` — after `mise-tasks` merges upstream
   (it is stacked on it for `mise.toml`).
3. `feature/tests` — after `show-panes`/`mise-tasks` land upstream (it
   tests those features).
4. Remaining small branches (`enforce-merge-pr`, `commit-issue-ref`,
   `fork-docs`) — last.

After each upstream merge: `git rebase upstream/master` the remaining
branches so each PR shows only its own commits, and re-merge the
rebased state into `main`.

## Sync with upstream

Fetch upstream without tags: upstream and this fork can both own `v*` tags,
and fetching upstream's tags otherwise fails noisily with "would clobber
existing tag" once the same tag name exists here:

```bash
git fetch upstream --no-tags
git checkout main && git merge upstream/master
```

Or disable upstream tag fetching once per clone:

```bash
git config remote.upstream.tagOpt --no-tags
```

Fork changes are additive; resolve conflicts by keeping both feature sets.

## Releasing

### Version and tag policy

Decision from #24 (2026-12-26): keep upstream-compatible `v*` tags for now;
do **not** introduce a fork-specific tag prefix. Handle collisions by version
selection instead:

- Do not publish the existing `v0.1.0` draft release. Upstream already owns a
  `v0.1.0` tag and release. The fork's own `v0.1.0` git tag is an accidental
  bootstrap artifact, but the public fork release line starts at `v0.1.1`.
- Stay below `1.0.0` until there is an explicit stability decision.
  release-plz's default `0.x` version rules already do this: `fix:` and
  `feat:` commits produce patch bumps, while breaking-change commits produce
  minor bumps (for example `0.1.x` to `0.2.0`), not `1.0.0`. Do not add a
  custom major-increment rule before making that stability decision.
- Before merging a release PR, compare the proposed tag with upstream's tags
  (`git ls-remote --tags upstream`). If upstream already owns that version,
  skip it and choose the next free patch/minor version instead of retagging
  or overwriting anything.
- Keep fetching upstream with `--no-tags` as documented above; upstream tag
  collisions are handled by release-version selection, not by importing or
  rewriting upstream tags.

Automated via **release-plz** (`release-plz.toml` +
`.github/workflows/release-plz.yml`):

1. `git_only = true` makes release-plz compare git tags rather than crates.io;
   this plugin is distributed through GitHub Releases only.
2. release-plz keeps a `release-plz-*` PR open on `main` — version bump
   (from conventional commits) + `CHANGELOG.md`. Merge it like any PR.
3. On merge it pushes tag `v*` → `build.yml` builds the wasm and creates
   the GitHub Release — draft by default, immediate publish when repo
   variable `AUTO_PUBLISH=true` (Actions > Variables).

`v0.1.1` is a deliberate one-time bootstrap because the accidental fork
`v0.1.0` tag made release-plz treat the initial feature set as released.
After that tag exists, future versions should again be derived from
conventional commits since the latest fork tag.

One manual setup step: create a fine-grained PAT (contents + pull-requests:
write, this repo only) and store it as Actions secret `RELEASE_PLZ_TOKEN`.
Tags pushed by the default `GITHUB_TOKEN` do not trigger other workflows,
so without it the release PR works but the tag won't start the build job.

## Local toolchain caveat

Homebrew `rust`/`rustup` formulae are **forbidden** on this machine (see
`HOMEBREW_FORBIDDEN_FORMULAE` in `/etc/homebrew/brew.env`): they shadow the
`~/.cargo/bin` rustup proxies and ship no `wasm32-wasip1` std. Always build
with the mise/rustup toolchain.
