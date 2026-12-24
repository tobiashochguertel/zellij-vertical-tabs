#!/bin/sh
# Merge a feature branch into the default branch via a pull request --
# branch protection on main requires PRs, and the repo allows merge
# commits only, so every change arrives via a --no-ff-style merge.
# Pushes the branch, opens a PR, merges it, then switches back to the
# feature branch (see FORK.md: branch first, then merge).
# Usage: scripts/merge.sh <branch>  (mise passes the arg as $usage_branch)
set -e
BRANCH="${usage_branch:-$1}"
git push origin "$BRANCH"
gh pr create --fill --base main --head "$BRANCH" || true
gh pr merge --merge "$BRANCH"
git checkout main
git pull
git checkout "$BRANCH"
