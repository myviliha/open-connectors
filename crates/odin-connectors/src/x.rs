//! X (API v2) with the person's OAuth 2.0 user token: mentions, direct messages, replies. A person is named by their numeric id
//! or their @username, which is looked up first.
use crate::{json_of, optional, text, unknown, Ctx, Error};
use serde_json::{json, Value};

const API: &str = "https://api.x.com/2";

async fn get(ctx: &Ctx, path: &str, query: &[(&str, &str)]) -> Result<Value, Error> {
    json_of(ctx.http.get(ctx.url(API, path)).bearer_auth(&ctx.token).query(query)).await
}

async fn post(ctx: &Ctx, path: &str, body: Value) -> Result<Value, Error> {
    json_of(ctx.http.post(ctx.url(API, path)).bearer_auth(&ctx.token).json(&body)).await
}

/// A person's numeric id, from the id or from @username.
async fn user_id(ctx: &Ctx, who: &str) -> Result<String, Error> {
    let who = who.trim_start_matches('@');
    if !who.is_empty() && who.chars().all(|c| c.is_ascii_digit()) {
        return Ok(who.to_string());
    }
    if who.is_empty() || who.len() > 15 || !who.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
        return Err(Error::Input("name a person by their @username or numeric id".into()));
    }
    let u = get(ctx, &format!("/users/by/username/{who}"), &[]).await?;
    u.pointer("/data/id").and_then(Value::as_str).map(str::to_string).ok_or_else(|| Error::Input(format!("no X account @{who}")))
}

pub async fn run(ctx: &Ctx, action: &str, input: &Value) -> Result<Value, Error> {
    match action {
        "search_mentions" => {
            let me = get(ctx, "/users/me", &[]).await?;
            let id = me
                .pointer("/data/id")
                .and_then(Value::as_str)
                .ok_or_else(|| Error::Provider { status: 200, message: "no account for this token".into() })?
                .to_string();
            let body = get(ctx, &format!("/users/{id}/mentions"), &[("max_results", "50"), ("tweet.fields", "author_id,created_at,conversation_id")]).await?;
            let words = optional(input, "query").map(str::to_lowercase);
            Ok(json!(body["data"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .iter()
                .filter(|t| words.as_ref().is_none_or(|w| t["text"].as_str().is_some_and(|s| s.to_lowercase().contains(w.as_str()))))
                .map(|t| json!({ "post": t["id"], "text": t["text"], "author": t["author_id"], "at": t["created_at"] }))
                .collect::<Vec<_>>()))
        }
        "read_direct_messages" => {
            let id = user_id(ctx, text(input, "with")?).await?;
            let body =
                get(ctx, &format!("/dm_conversations/with/{id}/dm_events"), &[("max_results", "50"), ("dm_event.fields", "sender_id,created_at,text")]).await?;
            Ok(json!(body["data"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .iter()
                .map(|e| json!({ "text": e["text"], "from": e["sender_id"], "at": e["created_at"] }))
                .collect::<Vec<_>>()))
        }
        "reply_to_post" => {
            let post_id = text(input, "post")?;
            if !post_id.chars().all(|c| c.is_ascii_digit()) {
                return Err(Error::Input("post is the numeric id of the post".into()));
            }
            let t = post(ctx, "/tweets", json!({ "text": text(input, "body")?, "reply": { "in_reply_to_tweet_id": post_id } })).await?;
            Ok(json!({ "posted": true, "post": t.pointer("/data/id") }))
        }
        "send_direct_message" => {
            let id = user_id(ctx, text(input, "to")?).await?;
            let d = post(ctx, &format!("/dm_conversations/with/{id}/messages"), json!({ "text": text(input, "body")? })).await?;
            Ok(json!({ "sent": true, "event": d.pointer("/data/dm_event_id") }))
        }
        other => Err(unknown("x", other)),
    }
}
