#!/bin/sh
# Merge a feature branch into the default branch (--no-ff), push both,
# and switch back to the feature branch (see FORK.md: branch first, then merge).
# Usage: scripts/merge.sh <branch>  (mise passes the arg as $usage_branch)
set -e
BRANCH="${usage_branch:-$1}"
git checkout main
git merge --no-ff "$BRANCH" -m "Merge branch '$BRANCH' into main"
git push origin "$BRANCH" main
git checkout "$BRANCH"
