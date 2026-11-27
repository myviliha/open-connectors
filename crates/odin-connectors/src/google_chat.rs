//! Google Chat (Chat API v1) with the person's token. The API has no search across spaces, so reading lists one space's recent
//! messages, optionally keeping those that contain the words asked for.
use crate::{json_of, optional, text, unknown, Ctx, Error};
use serde_json::{json, Value};

const API: &str = "https://chat.googleapis.com/v1";

/// `spaces/AAAA` from `AAAA` or `spaces/AAAA`; nothing else is a space.
fn space(v: &str) -> Result<String, Error> {
    let id = v.strip_prefix("spaces/").unwrap_or(v);
    if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-') {
        return Err(Error::Input("space is a Google Chat space id, such as spaces/AAAAxyz".into()));
    }
    Ok(format!("spaces/{id}"))
}

pub async fn run(ctx: &Ctx, action: &str, input: &Value) -> Result<Value, Error> {
    match action {
        "list_messages" => {
            let sp = space(text(input, "space")?)?;
            let body = json_of(
                ctx.http.get(ctx.url(API, &format!("/{sp}/messages"))).bearer_auth(&ctx.token).query(&[("pageSize", "50"), ("orderBy", "createTime desc")]),
            )
            .await?;
            let words = optional(input, "query").map(str::to_lowercase);
            Ok(json!(body["messages"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .iter()
                .filter(|m| words.as_ref().is_none_or(|w| m["text"].as_str().is_some_and(|t| t.to_lowercase().contains(w.as_str()))))
                .map(|m| json!({ "name": m["name"], "text": m["text"], "sender": m.pointer("/sender/displayName"), "sent": m["createTime"], "thread": m.pointer("/thread/name") }))
                .collect::<Vec<_>>()))
        }
        "post_message" => {
            let sp = space(text(input, "space")?)?;
            let body =
                json_of(ctx.http.post(ctx.url(API, &format!("/{sp}/messages"))).bearer_auth(&ctx.token).json(&json!({ "text": text(input, "body")? }))).await?;
            Ok(json!({ "posted": true, "name": body["name"] }))
        }
        other => Err(unknown("google-chat", other)),
    }
}
