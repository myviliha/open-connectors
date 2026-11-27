//! Each connector's actions, run against its provider's API with the person's own credential.
//!
//! The host (ODIN, or any MCP server built on this crate) has already checked the manifest and, for an action that writes, asked
//! the person. This crate only talks to the provider: it never stores a credential, a message or a file. Provider endpoints are
//! ported from Vercel's Chat SDK adapters (MIT, see NOTICE) and the providers' own API references.
//!
//! ```no_run
//! # async fn demo() -> Result<(), odin_connectors::Error> {
//! use odin_connectors::{run, Ctx};
//! let ctx = Ctx::new("the person's token");
//! let found = run(&ctx, "slack", "search_messages", &serde_json::json!({ "query": "invoice" })).await?;
//! # Ok(()) }
//! ```
use serde_json::Value;
use std::collections::HashMap;

pub mod discord;
pub mod github;
pub mod gitlab;
pub mod gmail;
pub mod google_chat;
pub mod linear;
pub mod meta;
pub mod notion;
pub mod slack;
pub mod teams;
pub mod telegram;
pub mod twilio;
pub mod twitch;
pub mod whatsapp;
pub mod x;

/// The connectors this crate runs, and their actions; a test checks it against every manifest.
pub const IMPLEMENTED: &[(&str, &[&str])] = &[
    ("slack", &["search_messages", "post_message"]),
    ("teams", &["search_messages", "post_message"]),
    ("gmail", &["search_mail", "read_message", "send_reply", "send_mail"]),
    ("google-chat", &["list_messages", "post_message"]),
    ("whatsapp-business", &["send_message"]),
    ("github", &["list_pull_requests", "read_pull_request", "comment_on_pull_request", "comment_on_issue"]),
    ("gitlab", &["list_merge_requests", "read_merge_request", "comment_on_merge_request", "comment_on_issue"]),
    ("linear", &["search_issues", "read_issue", "comment_on_issue"]),
    ("notion", &["search_pages", "read_page", "comment_on_page"]),
    ("discord", &["read_channel_messages", "send_message"]),
    ("telegram", &["send_message", "reply_to_message"]),
    ("x", &["search_mentions", "read_direct_messages", "reply_to_post", "send_direct_message"]),
    ("messenger", &["list_conversations", "send_message"]),
    ("instagram", &["list_conversations", "send_message"]),
    ("twilio", &["list_messages", "send_sms"]),
    ("twitch", &["send_chat_message"]),
];

/// What one call needs: the person's credential, an HTTP client, and the connector's settings (such as WhatsApp's phone number
/// id). `base` replaces the provider's address, for tests against a local mock.
pub struct Ctx {
    pub http: reqwest::Client,
    pub token: String,
    pub base: Option<String>,
    pub settings: HashMap<String, String>,
}

impl Ctx {
    pub fn new(token: impl Into<String>) -> Self {
        Self { http: reqwest::Client::new(), token: token.into(), base: None, settings: HashMap::new() }
    }

    /// Point every request at `base` instead of the provider (a test's mock server).
    pub fn with_base(mut self, base: impl Into<String>) -> Self {
        self.base = Some(base.into());
        self
    }

    pub fn with_setting(mut self, key: &str, value: impl Into<String>) -> Self {
        self.settings.insert(key.into(), value.into());
        self
    }

    fn url(&self, default_base: &str, path: &str) -> String {
        format!("{}{path}", self.base.as_deref().unwrap_or(default_base).trim_end_matches('/'))
    }

    fn setting(&self, key: &str) -> Result<&str, Error> {
        self.settings.get(key).map(String::as_str).filter(|v| !v.is_empty()).ok_or_else(|| Error::Setting(key.into()))
    }
}

/// Why an action did not run.
#[derive(Debug)]
pub enum Error {
    /// The connector or action is not one this crate runs.
    Unknown(String),
    /// The input is missing something or has the wrong shape.
    Input(String),
    /// A setting the connector needs is not set.
    Setting(String),
    /// The provider could not be reached.
    Network(String),
    /// The provider refused, with its status and its own words.
    Provider { status: u16, message: String },
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Unknown(w) => write!(f, "{w}"),
            Error::Input(w) => write!(f, "{w}"),
            Error::Setting(k) => write!(f, "the setting {k} is required"),
            Error::Network(w) => write!(f, "the provider did not answer: {w}"),
            Error::Provider { status, message } => write!(f, "the provider refused ({status}): {message}"),
        }
    }
}

impl std::error::Error for Error {}

/// Run `action` of `connector` with `input` (the JSON its manifest describes).
pub async fn run(ctx: &Ctx, connector: &str, action: &str, input: &Value) -> Result<Value, Error> {
    match connector {
        "slack" => slack::run(ctx, action, input).await,
        "teams" => teams::run(ctx, action, input).await,
        "gmail" => gmail::run(ctx, action, input).await,
        "google-chat" => google_chat::run(ctx, action, input).await,
        "whatsapp-business" => whatsapp::run(ctx, action, input).await,
        "github" => github::run(ctx, action, input).await,
        "gitlab" => gitlab::run(ctx, action, input).await,
        "linear" => linear::run(ctx, action, input).await,
        "notion" => notion::run(ctx, action, input).await,
        "discord" => discord::run(ctx, action, input).await,
        "telegram" => telegram::run(ctx, action, input).await,
        "x" => x::run(ctx, action, input).await,
        "messenger" => meta::run(ctx, meta::Surface::Messenger, action, input).await,
        "instagram" => meta::run(ctx, meta::Surface::Instagram, action, input).await,
        "twilio" => twilio::run(ctx, action, input).await,
        "twitch" => twitch::run(ctx, action, input).await,
        other => Err(Error::Unknown(format!("the connector {other} has no actions here yet"))),
    }
}

pub(crate) fn text<'a>(input: &'a Value, key: &str) -> Result<&'a str, Error> {
    input.get(key).and_then(Value::as_str).map(str::trim).filter(|v| !v.is_empty()).ok_or_else(|| Error::Input(format!("{key} is required")))
}

pub(crate) fn optional<'a>(input: &'a Value, key: &str) -> Option<&'a str> {
    input.get(key).and_then(Value::as_str).map(str::trim).filter(|v| !v.is_empty())
}

pub(crate) fn number(input: &Value, key: &str) -> Result<u64, Error> {
    input
        .get(key)
        .and_then(|v| v.as_u64().or_else(|| v.as_str().and_then(|s| s.trim().trim_start_matches('#').parse().ok())))
        .filter(|n| *n > 0)
        .ok_or_else(|| Error::Input(format!("{key} is a positive number")))
}

pub(crate) fn unknown(connector: &str, action: &str) -> Error {
    Error::Unknown(format!("{connector} has no action {action}"))
}

/// Send a request and read its JSON; a non-success status becomes [`Error::Provider`] with the provider's own message.
pub(crate) async fn json_of(req: reqwest::RequestBuilder) -> Result<Value, Error> {
    let res = req.send().await.map_err(|e| Error::Network(e.to_string()))?;
    let status = res.status();
    let body: Value = res.json().await.unwrap_or(Value::Null);
    if !status.is_success() {
        let message = body
            .pointer("/error/message")
            .or_else(|| body.get("error_description"))
            .or_else(|| body.get("error"))
            .or_else(|| body.get("message"))
            .or_else(|| body.get("description"))
            .map(|m| m.as_str().map(str::to_string).unwrap_or_else(|| m.to_string()))
            .unwrap_or_default();
        return Err(Error::Provider { status: status.as_u16(), message });
    }
    Ok(body)
}
