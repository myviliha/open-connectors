//! Twitch (Helix API) with the person's user token and the setting `client_id` (Twitch requires both on every request). Posting
//! needs the channel's broadcaster id and the sender's own id, both looked up first. Twitch may accept a message and still drop
//! it (AutoMod, slow mode); that is reported with Twitch's reason.
use crate::{json_of, text, unknown, Ctx, Error};
use serde_json::{json, Value};

const API: &str = "https://api.twitch.tv/helix";

async fn get(ctx: &Ctx, path: &str, query: &[(&str, &str)]) -> Result<Value, Error> {
    json_of(ctx.http.get(ctx.url(API, path)).bearer_auth(&ctx.token).header("client-id", ctx.setting("client_id")?).query(query)).await
}

pub async fn run(ctx: &Ctx, action: &str, input: &Value) -> Result<Value, Error> {
    match action {
        "send_chat_message" => {
            let channel = text(input, "channel")?.trim_start_matches('#').to_ascii_lowercase();
            if channel.is_empty() || channel.len() > 25 || !channel.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                return Err(Error::Input("channel is a Twitch channel name".into()));
            }
            let me = get(ctx, "/users", &[]).await?;
            let sender = me
                .pointer("/data/0/id")
                .and_then(Value::as_str)
                .ok_or_else(|| Error::Provider { status: 200, message: "no account for this token".into() })?
                .to_string();
            let ch = get(ctx, "/users", &[("login", channel.as_str())]).await?;
            let broadcaster = ch.pointer("/data/0/id").and_then(Value::as_str).ok_or_else(|| Error::Input(format!("no Twitch channel {channel}")))?.to_string();
            let body = json!({ "broadcaster_id": broadcaster, "sender_id": sender, "message": text(input, "body")? });
            let r = json_of(ctx.http.post(ctx.url(API, "/chat/messages")).bearer_auth(&ctx.token).header("client-id", ctx.setting("client_id")?).json(&body))
                .await?;
            let d = &r["data"][0];
            if d["is_sent"].as_bool() != Some(true) {
                return Err(Error::Provider {
                    status: 200,
                    message: d.pointer("/drop_reason/message").and_then(Value::as_str).unwrap_or("Twitch dropped the message").to_string(),
                });
            }
            Ok(json!({ "sent": true, "id": d["message_id"] }))
        }
        other => Err(unknown("twitch", other)),
    }
}
