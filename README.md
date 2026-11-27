# ODIN Open Connectors

Open-source connectors that let AI agents read and act in the tools a company works in (email, chat, documents, code, tickets,
cloud) with each person's own permissions. Every connector is an [MCP](https://modelcontextprotocol.io) server with an ODIN
manifest, so it works in any MCP client, and in [ODIN](https://viliha.com) it runs governed: every action that sends or changes
something asks the person first.

**Documentation: [viliha.com/connectors](https://viliha.com/connectors)** (building, testing, submitting and every connector's
reference).

## Connectors

| Connector | Reads | Acts (after the person approves) | Status |
|---|---|---|---|
| Slack | channels, threads | reply, post | in progress |
| Microsoft Teams | chats, channel messages | post | in progress |
| Gmail | messages, threads | reply, send | in progress |
| Google Chat | spaces, messages | post | in progress |
| WhatsApp Business | the business number's conversations | answer | in progress |
| GitHub, GitLab, Linear, Notion | issues, merge requests, comments | comment | planned |

Who maintains a connector:

- **Official:** maintained by the ODIN team in this repository.
- **Vendor-official:** maintained by the provider's own team, reviewed here.
- **Community:** built by anyone, reviewed before it is listed.

## How a connector is made

- `manifest.json`: what it reads, its actions and which of them write (`"approval": "ask"`), its events, how it signs in and every
  scope with why. Checked by `odin-connector-kit` and by ODIN's review.
- An MCP server (Rust: `odin-connector-kit` on the official Rust MCP SDK and axum).
- Credentials are passed in per call by the host; a connector never stores them.

## Contributing

Read [CONTRIBUTING.md](CONTRIBUTING.md). In short: fork on GitHub, open a pull request against `develop`, sign off your commits
(DCO). Security issues: [SECURITY.md](SECURITY.md), never a public issue.

## Licence

Apache License 2.0 ([LICENSE](LICENSE)). Parts are ported from Vercel's Chat SDK under the MIT License ([NOTICE](NOTICE)).
