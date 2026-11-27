//! Microsoft Teams through Microsoft Graph, with the person's delegated token. Search uses the Microsoft Search API over
//! `chatMessage` (needs `Chat.Read` or `ChannelMessage.Read.All`); posting goes to a chat (`ChatMessage.Send`).
use crate::{json_of, text, unknown, Ctx, Error};
use serde_json::{json, Value};

const GRAPH: &str = "https://graph.microsoft.com/v1.0";

pub async fn run(ctx: &Ctx, action: &str, input: &Value) -> Result<Value, Error> {
    match action {
        "search_messages" => {
            let req = json!({ "requests": [{ "entityTypes": ["chatMessage"], "query": { "queryString": text(input, "query")? }, "from": 0, "size": 25 }] });
            let body = json_of(ctx.http.post(ctx.url(GRAPH, "/search/query")).bearer_auth(&ctx.token).json(&req)).await?;
            let hits = body.pointer("/value/0/hitsContainers/0/hits").and_then(Value::as_array).cloned().unwrap_or_default();
            Ok(json!(hits
                .iter()
                .map(|h| json!({
                    "summary": h["summary"], "id": h.pointer("/resource/id"), "chat": h.pointer("/resource/chatId"),
                    "from": h.pointer("/resource/from/emailAddress/name"), "sent": h.pointer("/resource/createdDateTime"),
                }))
                .collect::<Vec<_>>()))
        }
        "post_message" => {
            let chat = text(input, "chat")?;
            let path = format!("/chats/{}/messages", enc(chat));
            let body =
                json_of(ctx.http.post(ctx.url(GRAPH, &path)).bearer_auth(&ctx.token).json(&json!({ "body": { "content": text(input, "body")? } }))).await?;
            Ok(json!({ "posted": true, "id": body["id"], "link": body["webUrl"] }))
        }
        other => Err(unknown("teams", other)),
    }
}

/// A path segment, percent-encoded (chat ids contain `:` and `@`).
pub(crate) fn enc(s: &str) -> String {
    s.bytes().map(|b| if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}
