//! Facebook Messenger and Instagram Direct, both on Meta's Send API: list the account's conversations, answer a person who
//! wrote. Messenger uses the Page's token on graph.facebook.com; Instagram the account's Instagram-login token on
//! graph.instagram.com. Meta lets a business answer within 24 hours of the person's last message (the refusal is passed on).
use crate::{json_of, text, unknown, Ctx, Error};
use serde_json::{json, Value};

#[derive(Clone, Copy)]
pub enum Surface {
    Messenger,
    Instagram,
}

impl Surface {
    fn api(self) -> &'static str {
        match self {
            Surface::Messenger => "https://graph.facebook.com/v21.0",
            Surface::Instagram => "https://graph.instagram.com/v21.0",
        }
    }
    fn name(self) -> &'static str {
        match self {
            Surface::Messenger => "messenger",
            Surface::Instagram => "instagram",
        }
    }
}

pub async fn run(ctx: &Ctx, s: Surface, action: &str, input: &Value) -> Result<Value, Error> {
    match action {
        "list_conversations" => {
            let q = [("platform", s.name()), ("fields", "participants,updated_time,messages.limit(1){message,from,created_time}")];
            let body = json_of(ctx.http.get(ctx.url(s.api(), "/me/conversations")).bearer_auth(&ctx.token).query(&q)).await?;
            Ok(json!(body["data"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .iter()
                .map(|c| json!({
                    "conversation": c["id"], "updated": c["updated_time"],
                    "with": c.pointer("/participants/data").and_then(Value::as_array).map(|ps| ps.iter().map(|p| json!({ "id": p["id"], "name": p.get("name").or_else(|| p.get("username")) })).collect::<Vec<_>>()),
                    "last": c.pointer("/messages/data/0/message"),
                }))
                .collect::<Vec<_>>()))
        }
        "send_message" => {
            let to = text(input, "to")?;
            if !to.chars().all(|c| c.is_ascii_digit()) {
                return Err(Error::Input("to is the person's id from a conversation (digits)".into()));
            }
            let mut body = json!({ "recipient": { "id": to }, "message": { "text": text(input, "body")? } });
            if matches!(s, Surface::Messenger) {
                body["messaging_type"] = json!("RESPONSE");
            }
            let r = json_of(ctx.http.post(ctx.url(s.api(), "/me/messages")).bearer_auth(&ctx.token).json(&body)).await?;
            Ok(json!({ "sent": true, "message": r["message_id"] }))
        }
        other => Err(unknown(s.name(), other)),
    }
}
