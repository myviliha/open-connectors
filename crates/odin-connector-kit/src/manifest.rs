//! The connector manifest and its rules: the same rules ODIN checks before a connector is listed.
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The directory sections a connector may sit in.
pub const SECTIONS: &[&str] =
    &["popular", "new", "code", "tracking", "documents", "email", "chat", "calendar", "files", "crm", "cloud", "logistics", "finance", "real-estate"];

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Scope {
    pub name: String,
    /// Why the connector needs it, in words a person reads before agreeing.
    pub why: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct SignIn {
    /// `oauth`, `token` or `none`.
    pub kind: String,
    #[serde(default)]
    pub provider: Option<String>,
    #[serde(default)]
    pub scopes: Vec<Scope>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Action {
    pub name: String,
    pub description: String,
    /// It sends or changes something outside the host.
    pub writes: bool,
    /// `ask`: the host asks the person before it runs. Required for every writing action.
    #[serde(default)]
    pub approval: Option<String>,
    /// The tool's input, as JSON Schema.
    pub input: Value,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Manifest {
    pub id: String,
    pub name: String,
    pub publisher: String,
    pub version: String,
    /// `available` or `coming`.
    pub status: String,
    #[serde(default)]
    pub ticket: Option<String>,
    pub description: String,
    pub sections: Vec<String>,
    pub sign_in: SignIn,
    pub reads: Vec<String>,
    pub actions: Vec<Action>,
    #[serde(default)]
    pub events: Vec<String>,
}

fn kebab(s: &str) -> bool {
    !s.is_empty() && s.len() <= 40 && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-') && !s.starts_with('-') && !s.ends_with('-')
}

fn snake(s: &str) -> bool {
    !s.is_empty() && s.len() <= 40 && s.chars().all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// Every rule the manifest breaks, in words; empty when it keeps them all.
pub fn problems(m: &Manifest) -> Vec<String> {
    let mut out = Vec::new();
    let id = if m.id.is_empty() { "a connector".to_string() } else { m.id.clone() };
    let mut say = |p: String| out.push(format!("{id}: {p}"));
    if !kebab(&m.id) {
        say("the id is lowercase letters, digits and hyphens, at most 40".into());
    }
    if m.name.trim().is_empty() || m.publisher.trim().is_empty() || m.description.trim().is_empty() {
        say("a name, a publisher and a description are required".into());
    }
    let semver = m.version.split('.').count() == 3 && m.version.split('.').all(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()));
    if !semver {
        say(format!("the version is major.minor.patch, not {}", m.version));
    }
    match m.status.as_str() {
        "available" => {}
        "coming" if m.ticket.as_deref().is_some_and(|t| !t.trim().is_empty()) => {}
        "coming" => say("a coming connector names the ticket that builds it".into()),
        other => say(format!("the status is available or coming, not {other}")),
    }
    if m.sections.is_empty() {
        say("it sits in at least one section".into());
    }
    for s in &m.sections {
        if !SECTIONS.contains(&s.as_str()) {
            say(format!("unknown section {s}"));
        }
    }
    match m.sign_in.kind.as_str() {
        "oauth" | "token" => {
            if m.sign_in.provider.as_deref().is_none_or(|p| p.trim().is_empty()) {
                say("a sign-in names its provider".into());
            }
            if m.sign_in.scopes.is_empty() {
                say("a sign-in lists the scopes it asks for".into());
            }
        }
        "none" if !m.sign_in.scopes.is_empty() => say("a connector with no sign-in asks for no scopes".into()),
        "none" => {}
        other => say(format!("the sign-in is oauth, token or none, not {other}")),
    }
    for sc in &m.sign_in.scopes {
        if sc.why.trim().len() < 8 {
            say(format!("the scope {} says why it is needed", sc.name));
        }
    }
    let mut names: Vec<&str> = Vec::new();
    for a in &m.actions {
        if !snake(&a.name) {
            say(format!("the action {} is lowercase letters, digits and underscores", a.name));
        }
        if names.contains(&a.name.as_str()) {
            say(format!("the action {} is named twice", a.name));
        }
        names.push(&a.name);
        if a.writes && a.approval.as_deref() != Some("ask") {
            say(format!("the action {} sends or changes something, so the host asks the person first (approval: ask)", a.name));
        }
        if a.input.get("type").and_then(Value::as_str) != Some("object") {
            say(format!("the action {} takes an object as input (JSON Schema)", a.name));
        }
    }
    for e in &m.events {
        if !e.contains('.') {
            say(format!("the event {e} is noun.verb, such as mail.received"));
        }
    }
    out
}

/// Parse a manifest and check it: the manifest, and every problem.
pub fn check(json: &str) -> (Option<Manifest>, Vec<String>) {
    match serde_json::from_str::<Manifest>(json) {
        Ok(m) => {
            let p = problems(&m);
            (Some(m), p)
        }
        Err(e) => (None, vec![format!("the manifest does not match the format: {e}")]),
    }
}
