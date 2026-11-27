//! Discord (API v10) with the bot's token (`Authorization: Bot ...`): read a channel the bot may see, post in it.
use crate::{json_of, text, unknown, Ctx, Error};
use serde_json::{json, Value};

const API: &str = "https://discord.com/api/v10";

/// A Discord id is a number (a snowflake).
fn snowflake(v: &str) -> Result<&str, Error> {
    if v.is_empty() || v.len() > 20 || !v.chars().all(|c| c.is_ascii_digit()) {
        return Err(Error::Input("channel is a Discord channel id (digits)".into()));
    }
    Ok(v)
}

pub async fn run(ctx: &Ctx, action: &str, input: &Value) -> Result<Value, Error> {
    let auth = format!("Bot {}", ctx.token);
    match action {
        "read_channel_messages" => {
            let ch = snowflake(text(input, "channel")?)?;
            let limit = input.get("limit").and_then(Value::as_u64).unwrap_or(50).clamp(1, 100).to_string();
            let rows =
                json_of(ctx.http.get(ctx.url(API, &format!("/channels/{ch}/messages"))).header("authorization", &auth).query(&[("limit", limit.as_str())]))
                    .await?;
            Ok(json!(rows
                .as_array()
                .cloned()
                .unwrap_or_default()
                .iter()
                .map(|m| json!({ "id": m["id"], "text": m["content"], "author": m.pointer("/author/username"), "at": m["timestamp"], "thread": m.pointer("/thread/id") }))
                .collect::<Vec<_>>()))
        }
        "send_message" => {
            let ch = snowflake(text(input, "channel")?)?;
            // Mentions are switched off, so a message never pings @everyone or a role by surprise.
            let body = json!({ "content": text(input, "body")?, "allowed_mentions": { "parse": [] } });
            let m = json_of(ctx.http.post(ctx.url(API, &format!("/channels/{ch}/messages"))).header("authorization", &auth).json(&body)).await?;
            Ok(json!({ "posted": true, "id": m["id"] }))
        }
        other => Err(unknown("discord", other)),
    }
}
