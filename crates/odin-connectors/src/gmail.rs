//! Gmail (Gmail API v1) with the person's token: search, read, reply in the same thread, send. A reply keeps the thread with
//! `threadId`, `In-Reply-To` and `References`, as Chat SDK's Gmail adapter does. Header values never carry a line break, so an
//! agent cannot add headers of its own.
use crate::{json_of, text, unknown, Ctx, Error};
use base64::Engine;
use serde_json::{json, Value};

const API: &str = "https://gmail.googleapis.com/gmail/v1/users/me";

fn header<'a>(msg: &'a Value, name: &str) -> &'a str {
    msg.pointer("/payload/headers")
        .and_then(Value::as_array)
        .and_then(|hs| hs.iter().find(|h| h["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(name))))
        .and_then(|h| h["value"].as_str())
        .unwrap_or("")
}

/// The first `text/plain` part of a message, decoded.
fn plain(part: &Value) -> Option<String> {
    if part["mimeType"].as_str() == Some("text/plain") {
        let data = part.pointer("/body/data")?.as_str()?;
        let bytes = base64::engine::general_purpose::URL_SAFE.decode(data).or_else(|_| base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(data)).ok()?;
        return Some(String::from_utf8_lossy(&bytes).into_owned());
    }
    part.get("parts")?.as_array()?.iter().find_map(plain)
}

fn one_line(v: &str, what: &str) -> Result<String, Error> {
    if v.contains(['\r', '\n']) {
        return Err(Error::Input(format!("{what} must be one line")));
    }
    Ok(v.to_string())
}

/// An RFC 5322 message, base64url as Gmail's `raw` wants it.
fn raw(headers: &[(&str, String)], body: &str) -> String {
    let mut m = String::new();
    for (k, v) in headers {
        m.push_str(&format!("{k}: {v}\r\n"));
    }
    m.push_str("Content-Type: text/plain; charset=UTF-8\r\nMIME-Version: 1.0\r\n\r\n");
    m.push_str(body);
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(m.as_bytes())
}

pub async fn run(ctx: &Ctx, action: &str, input: &Value) -> Result<Value, Error> {
    let get = |path: String| ctx.http.get(ctx.url(API, &path)).bearer_auth(&ctx.token);
    match action {
        "search_mail" => {
            let body = json_of(get("/messages".into()).query(&[("q", text(input, "query")?), ("maxResults", "20")])).await?;
            Ok(json!(body["messages"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .iter()
                .map(|m| json!({ "id": m["id"], "thread": m["threadId"] }))
                .collect::<Vec<_>>()))
        }
        "read_message" => {
            let m = json_of(get(format!("/messages/{}", crate::teams::enc(text(input, "id")?))).query(&[("format", "full")])).await?;
            Ok(json!({
                "id": m["id"], "thread": m["threadId"], "from": header(&m, "From"), "to": header(&m, "To"), "subject": header(&m, "Subject"),
                "date": header(&m, "Date"), "snippet": m["snippet"], "body": m.get("payload").and_then(plain),
            }))
        }
        "send_reply" => {
            let id = text(input, "id")?;
            let orig = json_of(get(format!("/messages/{}", crate::teams::enc(id))).query(&[("format", "metadata")])).await?;
            let msg_id = header(&orig, "Message-ID");
            let subject = header(&orig, "Subject");
            let subject = if subject.to_ascii_lowercase().starts_with("re:") { subject.to_string() } else { format!("Re: {subject}") };
            let to = header(&orig, "Reply-To");
            let to = if to.is_empty() { header(&orig, "From") } else { to };
            let refs = [header(&orig, "References"), msg_id].iter().filter(|s| !s.is_empty()).copied().collect::<Vec<_>>().join(" ");
            let r = raw(
                &[
                    ("To", one_line(to, "to")?),
                    ("Subject", one_line(&subject, "the subject")?),
                    ("In-Reply-To", one_line(msg_id, "the message id")?),
                    ("References", one_line(&refs, "references")?),
                ],
                text(input, "body")?,
            );
            let sent =
                json_of(ctx.http.post(ctx.url(API, "/messages/send")).bearer_auth(&ctx.token).json(&json!({ "raw": r, "threadId": orig["threadId"] }))).await?;
            Ok(json!({ "sent": true, "id": sent["id"], "thread": sent["threadId"] }))
        }
        "send_mail" => {
            let r = raw(&[("To", one_line(text(input, "to")?, "to")?), ("Subject", one_line(text(input, "subject")?, "the subject")?)], text(input, "body")?);
            let sent = json_of(ctx.http.post(ctx.url(API, "/messages/send")).bearer_auth(&ctx.token).json(&json!({ "raw": r }))).await?;
            Ok(json!({ "sent": true, "id": sent["id"], "thread": sent["threadId"] }))
        }
        other => Err(unknown("gmail", other)),
    }
}
