<div align="center">

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="brand/logo-white.svg">
  <img src="brand/logo-black.svg" alt="ODIN Open Connectors" width="520">
</picture>

# ODIN Open Connectors

### Open-source MCP connectors that let AI agents work in every tool your company uses, safely.

Slack, Microsoft Teams, Gmail, Google Chat, WhatsApp, Discord, Telegram, GitHub, GitLab, Linear, Notion, X, Messenger, Instagram, Twilio, Twitch, and the next one is yours.
Written in Rust. Speaks the [Model Context Protocol](https://modelcontextprotocol.io). Works with Claude, ChatGPT, Codex, Cursor and any MCP client.

[![CI](https://github.com/myviliha/open-connectors/actions/workflows/ci.yml/badge.svg?branch=develop)](https://github.com/myviliha/open-connectors/actions/workflows/ci.yml)
[![License: Apache 2.0](https://img.shields.io/badge/license-Apache%202.0-blue.svg)](LICENSE)
[![PRs welcome](https://img.shields.io/badge/PRs-welcome-brightgreen.svg)](CONTRIBUTING.md)
[![Built with Rust](https://img.shields.io/badge/built%20with-Rust-orange.svg)](https://www.rust-lang.org)
[![MCP](https://img.shields.io/badge/protocol-MCP-black.svg)](https://modelcontextprotocol.io)
[![GitHub stars](https://img.shields.io/github/stars/myviliha/open-connectors?style=social)](https://github.com/myviliha/open-connectors/stargazers)

**[Documentation](https://viliha.com/connectors)** · **[Connectors](#connectors)** · **[Build one in an afternoon](#build-a-connector-in-an-afternoon)** · **[Wanted](#wanted-pick-one)** · **[Contribute](#contribute)**

</div>

---

## Why this exists

AI agents are getting good at doing real work. Then they hit a wall: your messages are in Slack, your customers write on
WhatsApp, decisions sit in Gmail threads, and every agent needs its own fragile glue to reach any of it.

Most integrations solve this the risky way. They hand an agent a broad token and hope it behaves.

**Open Connectors takes a different approach:**

- **One connector, every agent.** Each connector is a standard MCP server. Write it once and it works in any MCP client.
- **The person's own permissions.** A connector acts as the person who signed in, never as a super-user.
- **Nothing sends without a yes.** Every action that sends or changes something is marked `"approval": "ask"`. The host asks
  the person before it runs.
- **Every scope explains itself.** The manifest says why each permission is needed, in plain words, so people can read it
  before they connect.
- **Read live, store nothing.** Connectors never copy your files or messages into storage, and they never keep credentials.

That last part matters. In [ODIN](https://viliha.com), connectors run governed: every action is checked, approved and recorded.
Anywhere else, you still get honest, minimal, auditable connectors.

## Connectors

| Connector | Reads | Acts (after the person approves) | Status |
|---|---|---|---|
| [Slack](https://viliha.com/connectors/slack/) | messages in the channels and conversations you can see (read live) | post message | in progress |
| [Microsoft Teams](https://viliha.com/connectors/teams/) | your chats and the channels you are in (read live) | post message | in progress |
| [Gmail](https://viliha.com/connectors/gmail/) | messages and threads in your mailbox (only when you ask, read live) | send reply, send mail | in progress |
| [Google Chat](https://viliha.com/connectors/google-chat/) | messages in the spaces you are in (read live) | post message | in progress |
| [WhatsApp Business](https://viliha.com/connectors/whatsapp-business/) | messages sent to and from your business number | send message | in progress |
| [Discord](https://viliha.com/connectors/discord/) | messages in the channels the bot is allowed in (read live) | send message | in progress |
| [Telegram](https://viliha.com/connectors/telegram/) | messages sent to your bot, as they arrive (Telegram keeps no history for bots) | send message, reply to message | in progress |
| [GitHub](https://viliha.com/connectors/github/) | pull requests, issues and their comments in the repositories you choose (read live) | comment on pull request, comment on issue | in progress |
| [GitLab](https://viliha.com/connectors/gitlab/) | merge requests, issues and their comments in the projects you reach (read live) | comment on merge request, comment on issue | in progress |
| [Linear](https://viliha.com/connectors/linear/) | issues and their comments in the teams you reach (read live) | comment on issue | in progress |
| [Notion](https://viliha.com/connectors/notion/) | pages and comments you share with the connection (read live) | comment on page | in progress |
| [X](https://viliha.com/connectors/x/) | posts that mention you and your direct messages (read live) | reply to post, send direct message | in progress |
| [Facebook Messenger](https://viliha.com/connectors/messenger/) | messages sent to and from your Facebook Page | send message | in progress |
| [Instagram Direct](https://viliha.com/connectors/instagram/) | direct messages sent to and from your business account | send message | in progress |
| [Twilio SMS](https://viliha.com/connectors/twilio/) | messages sent to and from your Twilio number | send sms | in progress |
| [Twitch](https://viliha.com/connectors/twitch/) | chat messages in the channels you choose, as they arrive | send chat message | in progress |

Every connector has a `manifest.json` in [`connectors/`](connectors). Read one: it is the clearest description of what a
connector can and cannot do.

## How it works

```
  Your AI agent  ──MCP──▶  connector  ──the person's own credential──▶  Slack, Gmail, Teams...
  (any MCP client)            │
                              └── manifest.json: what it reads, what it can do,
                                  which actions ask first, every scope and why
```

A connector is three things:

1. **`manifest.json`**: what it reads, its actions (and which of them write), its events, how it signs in, and every scope with
   the reason for it.
2. **An MCP server**: the tools an agent calls, built on the official Rust MCP SDK and axum.
3. **Tests** with recorded provider responses. Never a real token.

The `odin-connector-kit` crate does the boring, security-critical parts for you:

```rust
use odin_connector_kit::{manifest, webhook};

// Check a manifest against the rules every connector keeps.
let (parsed, problems) = manifest::check(&std::fs::read_to_string("connectors/slack/manifest.json")?);
assert!(problems.is_empty(), "{problems:?}");

// Verify an incoming Slack event: signature and a 5 minute replay window.
let genuine = webhook::slack(signing_secret, timestamp, body, signature, now, 300);
```

Signature checks for Slack, Discord (Ed25519), Telegram, Twilio, Twitch, X (with its CRC challenge), Linear, GitHub, GitLab,
Notion, Meta (WhatsApp, Messenger, Instagram) and [Standard Webhooks](https://www.standardwebhooks.com) are built in and tested.

## Use a connector in your MCP client

Each connector runs as an MCP server over stdio. Build once, then point your client at it with the person's own token:

```bash
cargo build --release -p odin-connectors-mcp
```

```json
{
  "mcpServers": {
    "slack": {
      "command": "/path/to/open-connectors/target/release/odin-connectors-mcp",
      "args": ["slack"],
      "env": { "ODIN_CONNECTOR_TOKEN": "xoxp-your-own-token" }
    }
  }
}
```

Settings a connector needs go in `ODIN_CONNECTOR_SETTING_<NAME>` (WhatsApp: `PHONE_NUMBER_ID`; GitLab: `HOST`; Twilio:
`ACCOUNT_SID` and `PHONE_NUMBER`; Twitch: `CLIENT_ID`). Tools that send or change something ask you to confirm in your client
before they run; a client that cannot ask gets a refusal, never a silent action.

## Use the actions from Rust

`odin-connectors` runs each connector's actions against its provider with the person's own token (no storage, no credentials
kept). All sixteen connectors are wired, every action in their manifests.

```rust
use odin_connectors::{run, Ctx};

let ctx = Ctx::new(person_token);
let found = run(&ctx, "gmail", "search_mail", &serde_json::json!({ "query": "from:bank" })).await?;
```

Every action is tested against a local mock of its provider: the exact request it sends and how it reads the answer,
refusals included.

## Build a connector in an afternoon

```bash
git clone https://github.com/myviliha/open-connectors
cd open-connectors
cargo t                         # every manifest and the kit, checked
cp -r connectors/slack connectors/your-tool
```

1. Edit `connectors/your-tool/manifest.json`: name, what it reads, its actions, the scopes and why.
2. Run `cargo t`. The kit tells you exactly what is missing, in plain words.
3. Add the MCP tools and tests with recorded responses.
4. Open a pull request. That's it.

The full guide, with the manifest reference and every rule explained, is at
**[viliha.com/connectors](https://viliha.com/connectors)**.

## Wanted: pick one

These are the connectors people are asking for. Most need only a manifest, two or three tools and a webhook check. Comment on
the issue (or [open one](../../issues/new?template=connector_request.md)) so two people don't build the same thing.

| Connector | Why it matters | Good first connector? |
|---|---|---|
| **LINE** | the leading messaging app in Thailand and Japan | yes |
| **Zalo** | the leading messaging app in Vietnam; no global AI tool connects it | yes |
| **Telegram** | bots and groups used by teams everywhere | yes |
| **Xero**, **QuickBooks Online** | where small companies keep their books | medium |
| **HubSpot**, **Zoho CRM**, **Salesforce** | sales decisions and customer context | medium |
| **Lark** | chat, docs and approvals in one suite | medium |
| **Zendesk**, **Freshdesk** | customer support conversations | medium |
| **Outlook**, **OneDrive**, **SharePoint** | the Microsoft 365 suite | medium |
| **Local accounting**: MISA, Jurnal, Accurate, AutoCount, SQL Account | the books of companies across Southeast Asia | medium |

Don't see your tool? Build it anyway. If your company uses it, someone else's does too.

## Contribute

Everyone is welcome, from a typo fix to a whole connector.

1. **Fork** this repository and branch from `develop`.
2. **Build** your change with tests (`cargo t` must pass).
3. **Sign off** each commit with `git commit -s` ([Developer Certificate of Origin](https://developercertificate.org)).
4. **Open a pull request** against `develop`.

A maintainer reviews it and merges it. Your commits keep your name and land here through our mirror. The details are in
[CONTRIBUTING.md](CONTRIBUTING.md).

Three kinds of connectors live here:

- **Official**: maintained by the ODIN team.
- **Vendor-official**: maintained by the provider's own team, reviewed here.
- **Community**: built by anyone, reviewed before it is listed. Your name goes on it.

Found a security issue? Please don't open a public issue. See [SECURITY.md](SECURITY.md).

## Contributors

Thank you to everyone who builds this.

<a href="https://github.com/myviliha/open-connectors/graphs/contributors">
  <img src="https://contrib.rocks/image?repo=myviliha/open-connectors" alt="Contributors to ODIN Open Connectors" />
</a>

## FAQ

**What is an MCP connector?**
A small server that speaks the Model Context Protocol, the open standard AI agents use to call tools. Any MCP client (Claude,
ChatGPT, Codex, Cursor and others) can use it.

**Do I need ODIN to use these connectors?**
No. They are standard MCP servers under Apache 2.0. ODIN adds governance: approvals, audit and company-wide rules.

**Can an agent send a message without asking?**
Not through a connector here. Every action that sends or changes something is marked `"approval": "ask"`, and the review
refuses a connector that skips it.

**Where are my credentials kept?**
Not in the connector. The host passes the person's own credential in for each call, and the connector never writes it anywhere.

**Why Rust?**
Small, fast, memory-safe servers that are easy to run anywhere. A TypeScript kit is planned.

## Licence

[Apache License 2.0](LICENSE). Parts are ported from Vercel's Chat SDK under the MIT License; see [NOTICE](NOTICE).

<div align="center">

**If this saves you from writing one more integration, give it a ⭐ so others find it.**

[viliha.com/connectors](https://viliha.com/connectors)

</div>
