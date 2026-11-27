//! Telegram (Bot API) with the bot's token, which Telegram puts in the address (`/bot<token>/method`). The Bot API answers
//! `"ok": false` with a description when it refuses. Bots cannot read history: messages arrive as webhook updates.
use crate::{json_of, number, text, unknown, Ctx, Error};
use serde_json::{json, Value};

const API: &str = "https://api.telegram.org";

async fn call(ctx: &Ctx, method: &str, body: Value) -> Result<Value, Error> {
    let body = json_of(ctx.http.post(ctx.url(API, &format!("/bot{}/{method}", ctx.token))).json(&body)).await?;
    if body.get("ok").and_then(Value::as_bool) != Some(true) {
        return Err(Error::Provider { status: 200, message: body["description"].as_str().unwrap_or("refused").to_string() });
    }
    Ok(body["result"].clone())
}

pub async fn run(ctx: &Ctx, action: &str, input: &Value) -> Result<Value, Error> {
    match action {
        "send_message" => {
            let m = call(ctx, "sendMessage", json!({ "chat_id": text(input, "chat")?, "text": text(input, "body")? })).await?;
            Ok(json!({ "sent": true, "message": m["message_id"] }))
        }
        "reply_to_message" => {
            let body =
                json!({ "chat_id": text(input, "chat")?, "text": text(input, "body")?, "reply_parameters": { "message_id": number(input, "message")? } });
            let m = call(ctx, "sendMessage", body).await?;
            Ok(json!({ "sent": true, "message": m["message_id"] }))
        }
        other => Err(unknown("telegram", other)),
    }
}
