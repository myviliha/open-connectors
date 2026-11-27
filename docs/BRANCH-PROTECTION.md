# Branch protection

GitLab (`git.avytrix.dev/viliha/open-connectors`) is the source; GitHub (`github.com/myviliha/open-connectors`) is a push mirror that
contributors fork and open pull requests on. These rules keep the two the same and make the review the only way in.

## GitLab

| Setting | Value |
|---|---|
| Default branch | `develop` |
| Protected branches | `develop`, `staging`, `main`: allowed to push **No one**; allowed to merge **Maintainers**; force push **off** |
| Merge requests | Pipelines must succeed; all threads resolved; at least **1 approval** from a code owner (CODEOWNERS); the author cannot approve |
| Merge method | **Merge commit** (no squash, no fast-forward rebase), so an imported pull request keeps its commit ids |
| Push rules | reject unsigned-off commits on protected branches is not available on GitLab Free: the import script checks the DCO instead |
| Repository mirroring | push mirror to GitHub over SSH (`git@github.com:myviliha/open-connectors.git`), **mirror only protected branches** plus tags, keep divergent refs **off**; GitLab shows the mirror's public key, added on GitHub as a **deploy key with write access** (no bot account or personal token) |

## GitHub (a ruleset on `develop`, `staging`, `main`)

Both rulesets are files: import `.github/rulesets/protected-branches.json` and `.github/rulesets/release-tags.json` (Settings, Rules, Rulesets, Import a ruleset).

| Rule | Value |
|---|---|
| Restrict updates | on, bypass list: **deploy keys only** (the mirror's key), so nobody merges a pull request on GitHub (the mirror would overwrite it) |
| Restrict deletions | on |
| Block force pushes | on (the mirror pushes fast-forward only) |
| Require a pull request before merging | not used: merges happen on GitLab |
| Repository settings | default branch `develop`; Issues on; Discussions on; **Private vulnerability reporting on**; Wiki off; Projects off |
| Actions | disabled for forks' pull requests by default ("Require approval for all outside collaborators"), so a fork's code never runs with secrets |
| About | website `https://viliha.com/connectors`; topics `mcp`, `connectors`, `ai-agents`, `rust`, `odin`, `governance` |

## How a contribution flows

1. A contributor forks on GitHub and opens a pull request against `develop`, with signed-off commits.
2. A maintainer reviews it on GitHub, then runs `scripts/import-pr.sh <number>`: the commits go to GitLab unchanged as a merge
   request against `develop`.
3. The pipeline runs on GitLab; a code owner approves; a maintainer merges it with a merge commit.
4. The mirror pushes `develop` to GitHub; the pull request's commits are now in `develop`, so GitHub marks it merged.
5. Releases move `develop` to `staging` to `main` on GitLab, and the mirror carries them to GitHub.

Owner: Eric applies these settings (CI, mirrors and repository settings are his); a maintainer runs the import.
