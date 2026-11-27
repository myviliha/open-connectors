#!/bin/sh
# Bring a GitHub pull request into GitLab as a merge request against develop, with its commits unchanged (a maintainer runs it after
# reviewing the pull request). Merge it on GitLab with a merge commit, never a squash or rebase, so the commits keep their ids: when
# the mirror pushes develop back to GitHub, GitHub marks the pull request as merged.
#   usage: scripts/import-pr.sh <pull request number>
set -eu
n="${1:?the pull request number}"
case "$n" in *[!0-9]*) echo "the pull request number is digits only" >&2; exit 1 ;; esac
github="${GITHUB_REMOTE:-https://github.com/myviliha/open-connectors.git}"
branch="github-pr-$n"
git fetch "$github" "pull/$n/head:$branch"
# Every commit must be signed off (DCO) before it enters GitLab.
base=$(git merge-base "$branch" origin/develop)
missing=$(git log --format='%H %s' "$base..$branch" | while read -r sha subject; do git show -s --format=%B "$sha" | grep -q '^Signed-off-by: ' || echo "$sha $subject"; done)
if [ -n "$missing" ]; then
  echo "these commits are not signed off (git commit -s); ask the contributor to sign them off:" >&2
  echo "$missing" >&2
  exit 1
fi
git push origin "$branch"
glab mr create --source-branch "$branch" --target-branch develop --title "GitHub #$n: $(git log -1 --format=%s "$branch")" \
  --description "From https://github.com/myviliha/open-connectors/pull/$n. Merge with a merge commit (no squash, no rebase) so GitHub marks the pull request merged." --yes
