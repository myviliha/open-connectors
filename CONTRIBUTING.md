# Contributing to ODIN Open Connectors

Thank you for helping. This page says how a change gets from your fork into a release.

## Where the code lives

The repository is maintained on GitLab (`git.avytrix.dev/viliha/open-connectors`) and mirrored to GitHub
(`github.com/myviliha/open-connectors`). You contribute on GitHub; maintainers bring your pull request into GitLab, where it is
reviewed and merged, and the mirror brings the merged result back to GitHub. Your commits keep your name.

## Branches

- `develop`: where changes land. Open pull requests against it.
- `staging`: the release candidate, tested before a release.
- `main`: released code. Nobody pushes to `staging` or `main`; they move by merge from `develop`, then `staging`.

On GitHub every branch is written only by the mirror, so a pull request is never merged there directly.

## Steps

1. Open an issue first for a new connector or a large change, so we agree on the approach.
2. Fork the repository on GitHub and branch from `develop`.
3. Make the change, with tests. A connector needs its `manifest.json` (it must pass `odin-connector-kit`'s checks), its MCP tools,
   its webhook check if it receives events, and tests with recorded provider responses (never a real token).
4. Sign off every commit (`git commit -s`), which certifies the [Developer Certificate of Origin](https://developercertificate.org).
5. Open a pull request against `develop` and fill in the template.
6. A maintainer reviews it, brings it into GitLab as a merge request, and merges it there. The pull request on GitHub then shows
   your commits in `develop`.

## Rules every connector keeps

- Every action that sends or changes something has `"approval": "ask"`: the host asks the person before it runs.
- Every scope says why it is needed; ask for the least.
- Credentials are passed in per call; a connector never writes them anywhere.
- Read live; never copy a provider's files or messages into storage.
- Plain words in descriptions.

## Code of conduct

Everyone here follows our [Code of Conduct](CODE_OF_CONDUCT.md).
