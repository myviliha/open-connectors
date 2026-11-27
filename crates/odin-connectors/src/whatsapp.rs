//! WhatsApp Business (Cloud API on Meta's Graph API) with the business's system user token. Needs the setting
//! `phone_number_id`. A free-form text reaches a person only within 24 hours of their last message; outside it Meta refuses and
//! a template message is needed (the refusal is passed on in Meta's words). The Cloud API keeps no history to read back:
//! conversations arrive as webhook events.
use crate::{json_of, text, unknown, Ctx, Error};
use serde_json::{json, Value};

const GRAPH: &str = "https://graph.facebook.com/v21.0";

pub async fn run(ctx: &Ctx, action: &str, input: &Value) -> Result<Value, Error> {
    match action {
        "send_message" => {
            let to: String = text(input, "to")?.chars().filter(|c| c.is_ascii_digit()).collect();
            if to.len() < 7 {
                return Err(Error::Input("to is a phone number with its country code, such as +6591234567".into()));
            }
            let path = format!("/{}/messages", crate::teams::enc(ctx.setting("phone_number_id")?));
            let req = json!({ "messaging_product": "whatsapp", "recipient_type": "individual", "to": to, "type": "text", "text": { "preview_url": false, "body": text(input, "body")? } });
            let body = json_of(ctx.http.post(ctx.url(GRAPH, &path)).bearer_auth(&ctx.token).json(&req)).await?;
            Ok(json!({ "sent": true, "id": body.pointer("/messages/0/id") }))
        }
        other => Err(unknown("whatsapp-business", other)),
    }
}
