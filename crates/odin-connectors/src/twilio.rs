//! Twilio Messaging (REST API 2010-04-01): the token is the account's auth token, with the settings `account_sid` and
//! `phone_number` (the Twilio number that sends). Requests use HTTP Basic auth and form bodies, as Twilio expects.
use crate::{json_of, text, unknown, Ctx, Error};
use serde_json::{json, Value};

const API: &str = "https://api.twilio.com/2010-04-01";

fn e164(v: &str, what: &str) -> Result<String, Error> {
    let digits: String = v.chars().filter(|c| c.is_ascii_digit()).collect();
    if digits.len() < 7 || digits.len() > 15 {
        return Err(Error::Input(format!("{what} is a phone number with its country code, such as +6591234567")));
    }
    Ok(format!("+{digits}"))
}

fn row(m: &Value) -> Value {
    json!({ "id": m["sid"], "from": m["from"], "to": m["to"], "text": m["body"], "at": m["date_sent"], "status": m["status"] })
}

pub async fn run(ctx: &Ctx, action: &str, input: &Value) -> Result<Value, Error> {
    let sid = ctx.setting("account_sid")?;
    if !sid.starts_with("AC") || !sid[2..].chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(Error::Setting("account_sid (AC followed by hex digits)".into()));
    }
    let path = format!("/Accounts/{sid}/Messages.json");
    match action {
        "list_messages" => {
            let with = e164(text(input, "with")?, "with")?;
            let mut rows = Vec::new();
            for side in ["To", "From"] {
                let body =
                    json_of(ctx.http.get(ctx.url(API, &path)).basic_auth(sid, Some(&ctx.token)).query(&[(side, with.as_str()), ("PageSize", "50")])).await?;
                rows.extend(body["messages"].as_array().cloned().unwrap_or_default().iter().map(row));
            }
            Ok(json!(rows))
        }
        "send_sms" => {
            let form =
                [("To", e164(text(input, "to")?, "to")?), ("From", ctx.setting("phone_number")?.to_string()), ("Body", text(input, "body")?.to_string())];
            let m = json_of(ctx.http.post(ctx.url(API, &path)).basic_auth(sid, Some(&ctx.token)).form(&form)).await?;
            Ok(json!({ "sent": true, "id": m["sid"], "status": m["status"] }))
        }
        other => Err(unknown("twilio", other)),
    }
}
