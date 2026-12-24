#!/bin/sh
# Merge a feature branch into the default branch via a pull request --
# branch protection on main requires PRs, and the repo allows merge
# commits only, so every change arrives via a --no-ff-style merge.
# Pushes the branch, opens a PR, merges it, then switches back to the
# feature branch (see FORK.md: branch first, then merge).
# Usage: scripts/merge.sh <branch>  (mise passes the arg as $usage_branch)
set -e
BRANCH="${usage_branch:-$1}"
REPO=$(git remote get-url origin | sed 's|.*github.com[:/]||; s|\.git$||')

# gh needs a token that can create/merge PRs on this fork: if the env
# token can't (e.g. a fine-grained PAT without PR scope), fall back to
# the keyring login. -R is required: on a fork, gh defaults a PR's base
# to the *upstream* repo.
GH=gh
if ! gh pr list -R "$REPO" >/dev/null 2>&1; then
  GH="env -u GH_TOKEN -u GITHUB_TOKEN gh"
fi

git push origin "$BRANCH"
$GH pr create -R "$REPO" --fill --base main --head "$BRANCH" || true
$GH pr merge -R "$REPO" --merge "$BRANCH"
# GitHub's merge commit can lag the merge API response — poll the fetch.
for _ in 1 2 3 4 5; do
  git fetch origin main
  git merge-base --is-ancestor "$BRANCH" FETCH_HEAD && break
  sleep 2
done
git checkout main
git merge --ff-only origin/main
git checkout "$BRANCH"
