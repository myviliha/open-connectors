//! Slack (Web API). `search.messages` needs a user token with `search:read`; `chat.postMessage` posts as the person or the app.
//! Slack answers 200 with `"ok": false` and an error code when it refuses, so that is turned into a refusal here.
use crate::{json_of, text, unknown, Ctx, Error};
use serde_json::{json, Value};

const API: &str = "https://slack.com/api";

async fn call(req: reqwest::RequestBuilder) -> Result<Value, Error> {
    let body = json_of(req).await?;
    if body.get("ok").and_then(Value::as_bool) != Some(true) {
        let code = body.get("error").and_then(Value::as_str).unwrap_or("unknown_error").to_string();
        return Err(Error::Provider { status: 200, message: code });
    }
    Ok(body)
}

pub async fn run(ctx: &Ctx, action: &str, input: &Value) -> Result<Value, Error> {
    match action {
        "search_messages" => {
            let q = text(input, "query")?;
            let body = call(ctx.http.get(ctx.url(API, "/search.messages")).bearer_auth(&ctx.token).query(&[("query", q), ("count", "20")])).await?;
            let matches = body.pointer("/messages/matches").and_then(Value::as_array).cloned().unwrap_or_default();
            Ok(json!(matches
                .iter()
                .map(|m| json!({
                    "text": m["text"], "user": m.get("username").or_else(|| m.get("user")), "channel": m.pointer("/channel/name"),
                    "channel_id": m.pointer("/channel/id"), "ts": m["ts"], "link": m["permalink"],
                }))
                .collect::<Vec<_>>()))
        }
        "post_message" => {
            let body = call(
                ctx.http
                    .post(ctx.url(API, "/chat.postMessage"))
                    .bearer_auth(&ctx.token)
                    .json(&json!({ "channel": text(input, "channel")?, "text": text(input, "body")? })),
            )
            .await?;
            Ok(json!({ "posted": true, "channel": body["channel"], "ts": body["ts"] }))
        }
        other => Err(unknown("slack", other)),
    }
}
