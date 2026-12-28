# Changelog

All notable changes to this project will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [0.3.0](https://github.com/tobiashochguertel/zellij-vertical-tabs/compare/v0.2.0...v0.3.0) - 2026-12-28

### Other

- document z4h nested-tmux sidebar artifact ([#41](https://github.com/tobiashochguertel/zellij-vertical-tabs/pull/41))
- *(e2e)* add pinned zellij compatibility matrix
- run host tests in GitHub Actions ([#28](https://github.com/tobiashochguertel/zellij-vertical-tabs/pull/28))

## [0.2.0](https://github.com/tobiashochguertel/zellij-vertical-tabs/compare/v0.1.2...v0.2.0) - 2026-12-28

### Fixed

- *(plugin)* [**breaking**] migrate to zellij 0.46 shared runtime ([#38](https://github.com/tobiashochguertel/zellij-vertical-tabs/pull/38))

## [0.1.2](https://github.com/tobiashochguertel/zellij-vertical-tabs/compare/v0.1.1...v0.1.2) - 2026-12-27

### Fixed

- *(docs)* point installation metadata at the fork ([#29](https://github.com/tobiashochguertel/zellij-vertical-tabs/pull/29))

## [0.1.1](https://github.com/tobiashochguertel/zellij-vertical-tabs/releases/tag/v0.1.1) - 2026-12-27

First public fork release. The prepared `v0.1.0` release was intentionally
left unpublished because upstream already owns an unrelated `v0.1.0` release.

### Added

- *(hooks)* require work-item ref (#N) in commit messages on feature/* ([#6](https://github.com/tobiashochguertel/zellij-vertical-tabs/pull/6))
- *(mise)* merge via PR — main now enforces PR+merge-commit ([#2](https://github.com/tobiashochguertel/zellij-vertical-tabs/pull/2))
- *(mise)* add coverage task via cargo-llvm-cov ([#1](https://github.com/tobiashochguertel/zellij-vertical-tabs/pull/1))
- *(mise)* add merge task that returns to the feature branch ([#2](https://github.com/tobiashochguertel/zellij-vertical-tabs/pull/2))
- *(mise)* add test task running on the host target

### Fixed

- *(release)* use git tags instead of a cargo registry for release state ([#34](https://github.com/tobiashochguertel/zellij-vertical-tabs/issues/34))
- *(release)* provision the wasm target for semver checks in the release workflow ([#34](https://github.com/tobiashochguertel/zellij-vertical-tabs/issues/34))
- *(mise)* poll origin/main after PR merge — the merge commit lags the API ([#2](https://github.com/tobiashochguertel/zellij-vertical-tabs/pull/2))
- *(mise)* merge.sh -R flag (fork PR base) + keyring token fallback ([#2](https://github.com/tobiashochguertel/zellij-vertical-tabs/pull/2))
- isolate mise 'try' task in .try/ config dir
- match activity payloads to tabs by pane id, not title text
- prune stale activity entries on render
- pin zellij-tile git dependency to a specific rev instead of main
- normalize name in activity pipe insert to match render lookup

### Other

- release-plz for version bumps, changelog PRs and v* tags ([#20](https://github.com/tobiashochguertel/zellij-vertical-tabs/pull/20))
- pin rust = 1.101.0 instead of floating latest ([#18](https://github.com/tobiashochguertel/zellij-vertical-tabs/pull/18))
- run workflows via mise-action; AUTO_PUBLISH controls draft ([#16](https://github.com/tobiashochguertel/zellij-vertical-tabs/pull/16))
- reformat with rustfmt from current stable ([#13](https://github.com/tobiashochguertel/zellij-vertical-tabs/pull/13))
- trigger build+lint workflows on main as well as master ([#13](https://github.com/tobiashochguertel/zellij-vertical-tabs/pull/13))
- *(e2e)* cover focused-pane styling, sync indicator; doc click gap ([#10](https://github.com/tobiashochguertel/zellij-vertical-tabs/pull/10))
- *(e2e)* cover tab/pane workflows, overflow, activity, styling ([#10](https://github.com/tobiashochguertel/zellij-vertical-tabs/pull/10))
- everything is upstream-bound — the branch queue model ([#8](https://github.com/tobiashochguertel/zellij-vertical-tabs/pull/8))
- e2e harness — real zellij session in tmux with dedicated fixtures ([#1](https://github.com/tobiashochguertel/zellij-vertical-tabs/pull/1))
- move mise task bodies to scripts/ + document convention ([#1](https://github.com/tobiashochguertel/zellij-vertical-tabs/pull/1))
- FORK.md — fork workflow, branch model, and guardrails
- sync Cargo.lock package name with renamed crate ([#1](https://github.com/tobiashochguertel/zellij-vertical-tabs/pull/1))
- extract build_frame() and cover the full frame pipeline ([#1](https://github.com/tobiashochguertel/zellij-vertical-tabs/pull/1))
- split lib/bin and organize tests into unit/integration/e2e dirs
- add unit tests for src/main.rs ([#1](https://github.com/tobiashochguertel/zellij-vertical-tabs/pull/1))
- Merge branch 'feature/mise-tasks' into main
- Merge upstream PR #4 (activity-normalize fix)
- pre-commit hook blocking direct commits to the default branch
- document branch-first workflow in AGENTS.md
- pin zellij-tile to v0.45.1 for native test stubs
- refer to default branch instead of master
- make AGENTS.md generic (upstream-friendly)
- add mise.toml build tasks and AGENTS.md contributor notes
- Add set-default target to wire up default_layout in config.kdl
- update docs
- add diataxis documentation
- add note to readme
- use installed plugin path and enable show_panes
- show panes under active tab
- bump GitHub Actions off deprecated Node 20
- Add optional activity rows fed by an 'activity' pipe message
- update
- remove deprecated mode field
- rename to examples
- update screenshot
- lint
