//! Webhook signature checks, as providers sign their events. Every comparison is constant-time (through `hmac`'s `verify_slice`).
//! Ported from Vercel's Chat SDK adapters (MIT, see NOTICE): Slack (`adapter-slack/src/webhook/verify.ts`), Meta for WhatsApp and
//! the same `X-Hub-Signature-256` scheme GitHub uses (`adapter-shared/src/meta.ts`), Standard Webhooks for GitLab
//! (`adapter-gitlab/src/index.ts`), Notion (`adapter-notion/src/utils.ts`), Discord, Twilio, Twitch, X, Linear and Telegram.
use base64::Engine;
use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;

type HmacSha256 = Hmac<Sha256>;

fn mac(key: &[u8]) -> HmacSha256 {
    HmacSha256::new_from_slice(key).expect("HMAC takes a key of any length")
}

fn hex(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) {
        return None;
    }
    (0..s.len()).step_by(2).map(|i| u8::from_str_radix(&s[i..i + 2], 16).ok()).collect()
}

/// Slack: `X-Slack-Signature` is `v0=` and the hex HMAC-SHA256 of `v0:{X-Slack-Request-Timestamp}:{body}` with the signing secret.
/// A request older or newer than `max_skew_seconds` (300 in Slack's guidance) from `now` is refused, against replays.
pub fn slack(signing_secret: &str, timestamp: &str, body: &[u8], signature: &str, now: i64, max_skew_seconds: i64) -> bool {
    let Ok(ts) = timestamp.parse::<i64>() else { return false };
    if (now - ts).abs() > max_skew_seconds {
        return false;
    }
    let Some(given) = signature.strip_prefix("v0=").and_then(hex) else { return false };
    let mut m = mac(signing_secret.as_bytes());
    m.update(format!("v0:{timestamp}:").as_bytes());
    m.update(body);
    m.verify_slice(&given).is_ok()
}

/// Meta (WhatsApp, Messenger, Instagram) and GitHub: `X-Hub-Signature-256` is `sha256=` and the hex HMAC-SHA256 of the raw body
/// with the app secret (Meta) or the webhook secret (GitHub). Notion's `X-Notion-Signature` uses the same form with its verification
/// token.
pub fn sha256_header(secret: &str, body: &[u8], signature: &str) -> bool {
    let Some(given) = signature.strip_prefix("sha256=").and_then(hex) else { return false };
    let mut m = mac(secret.as_bytes());
    m.update(body);
    m.verify_slice(&given).is_ok()
}

/// Meta's subscription handshake: the GET carries `hub.mode=subscribe`, `hub.verify_token` and `hub.challenge`; answer the challenge
/// only when the token is yours.
pub fn meta_handshake<'a>(mode: &str, verify_token: &str, challenge: &'a str, expected_token: &str) -> Option<&'a str> {
    (mode == "subscribe" && !expected_token.is_empty() && verify_token == expected_token).then_some(challenge)
}

/// Standard Webhooks (GitLab's signing token): `webhook-signature` holds one or more `v1,<base64 HMAC-SHA256>` of
/// `{webhook-id}.{webhook-timestamp}.{body}` with the key; a request outside `max_skew_seconds` of `now` is refused.
pub fn standard_webhooks(key: &[u8], id: &str, timestamp: &str, body: &[u8], signature_header: &str, now: i64, max_skew_seconds: i64) -> bool {
    let Ok(ts) = timestamp.parse::<i64>() else { return false };
    if (now - ts).abs() > max_skew_seconds {
        return false;
    }
    signature_header.split(' ').filter_map(|s| s.strip_prefix("v1,")).filter_map(|b| base64::engine::general_purpose::STANDARD.decode(b).ok()).any(|given| {
        let mut m = mac(key);
        m.update(format!("{id}.{timestamp}.").as_bytes());
        m.update(body);
        m.verify_slice(&given).is_ok()
    })
}

/// Equal in constant time: the time taken does not tell how many leading bytes matched.
fn ct_eq(a: &[u8], b: &[u8]) -> bool {
    a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// A shared secret sent as a header, compared in constant time: Telegram's `X-Telegram-Bot-Api-Secret-Token` (set with
/// `setWebhook`) and GitLab's `X-Gitlab-Token`. An empty expected secret never matches.
pub fn secret_token(expected: &str, given: &str) -> bool {
    !expected.is_empty() && ct_eq(expected.as_bytes(), given.as_bytes())
}

/// Discord interactions: `X-Signature-Ed25519` is the hex Ed25519 signature of `{X-Signature-Timestamp}{body}` by Discord, checked
/// with the application's public key (hex, from the developer portal). Ported from `adapter-discord`.
pub fn discord(public_key_hex: &str, timestamp: &str, body: &[u8], signature_hex: &str) -> bool {
    use ed25519_dalek::{Signature, Verifier, VerifyingKey};
    let (Some(key), Some(sig)) = (hex(public_key_hex), hex(signature_hex)) else { return false };
    let (Ok(key), Ok(sig)) = (<[u8; 32]>::try_from(key.as_slice()), <[u8; 64]>::try_from(sig.as_slice())) else { return false };
    let Ok(key) = VerifyingKey::from_bytes(&key) else { return false };
    let mut msg = timestamp.as_bytes().to_vec();
    msg.extend_from_slice(body);
    key.verify(&msg, &Signature::from_bytes(&sig)).is_ok()
}

/// The string Twilio signs: the full webhook URL, then for a form POST each parameter name followed by its value, sorted by name
/// and then by value. Ported from `adapter-twilio` (`twilioSignatureBase`).
pub fn twilio_base(url: &str, params: &[(&str, &str)]) -> String {
    let mut sorted: Vec<(&str, &str)> = params.to_vec();
    sorted.sort();
    sorted.dedup();
    sorted.iter().fold(url.to_string(), |mut s, (k, v)| {
        s.push_str(k);
        s.push_str(v);
        s
    })
}

/// Twilio: `X-Twilio-Signature` is the base64 HMAC-SHA1 of [`twilio_base`] with the account's auth token. For a GET, pass no params
/// (the query is part of the URL).
pub fn twilio(auth_token: &str, url: &str, params: &[(&str, &str)], signature: &str) -> bool {
    let Ok(given) = base64::engine::general_purpose::STANDARD.decode(signature) else { return false };
    let mut m = Hmac::<sha1::Sha1>::new_from_slice(auth_token.as_bytes()).expect("HMAC takes a key of any length");
    m.update(twilio_base(url, params).as_bytes());
    m.verify_slice(&given).is_ok()
}

/// Twitch EventSub: `Twitch-Eventsub-Message-Signature` is `sha256=` and the hex HMAC-SHA256 of `{message id}{timestamp}{body}` with
/// the subscription's secret. Twitch asks that a message older than ten minutes, or a message id seen before, is refused: the caller
/// keeps the ids. Ported from `adapter-twitch`.
pub fn twitch(secret: &str, message_id: &str, timestamp: &str, body: &[u8], signature: &str) -> bool {
    let Some(given) = signature.strip_prefix("sha256=").and_then(hex) else { return false };
    let mut m = mac(secret.as_bytes());
    m.update(message_id.as_bytes());
    m.update(timestamp.as_bytes());
    m.update(body);
    m.verify_slice(&given).is_ok()
}

/// X (Account Activity): `X-Twitter-Webhooks-Signature` is `sha256=` and the base64 HMAC-SHA256 of the body with the app's consumer
/// secret. Ported from `adapter-x`.
pub fn x(consumer_secret: &str, body: &[u8], signature: &str) -> bool {
    let Some(given) = signature.strip_prefix("sha256=").and_then(|b| base64::engine::general_purpose::STANDARD.decode(b).ok()) else { return false };
    let mut m = mac(consumer_secret.as_bytes());
    m.update(body);
    m.verify_slice(&given).is_ok()
}

/// X's challenge (CRC): answer `{"response_token": <this>}` to the GET carrying `crc_token`.
pub fn x_crc_response(consumer_secret: &str, crc_token: &str) -> String {
    let mut m = mac(consumer_secret.as_bytes());
    m.update(crc_token.as_bytes());
    format!("sha256={}", base64::engine::general_purpose::STANDARD.encode(m.finalize().into_bytes()))
}

/// Linear: `Linear-Signature` is the hex HMAC-SHA256 of the body with the webhook secret, and the body's `webhookTimestamp`
/// (milliseconds) must be within `max_skew_ms` of `now_ms` (Linear's guidance: one minute). As `@linear/sdk`'s webhook client.
pub fn linear(secret: &str, body: &[u8], signature_hex: &str, webhook_timestamp_ms: i64, now_ms: i64, max_skew_ms: i64) -> bool {
    if (now_ms - webhook_timestamp_ms).abs() > max_skew_ms {
        return false;
    }
    let Some(given) = hex(signature_hex) else { return false };
    let mut m = mac(secret.as_bytes());
    m.update(body);
    m.verify_slice(&given).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn telegram_and_gitlab_secret_tokens() {
        assert!(secret_token("telegram-test-token", "telegram-test-token"));
        assert!(!secret_token("telegram-test-token", "telegram-test-tokeN"));
        assert!(!secret_token("telegram-test-token", "telegram"));
        assert!(!secret_token("", ""), "an empty secret never matches");
    }

    #[test]
    fn discord_accepts_its_ed25519_signature_only() {
        // Key from the bytes 0..32 and the signature, computed with Python's cryptography package.
        let pk = "03a107bff3ce10be1d70dd18e74bc09967e4d6309ba50d5f1ddc8664125531b8";
        let sig = "c1098e97d711377f30225d53d94b89d43537f92e5b3afaddc590781b1f9f9d4b2eeab335d370be3b9a090bc61a85b86448bc140dcd195f1569c2bff181257607";
        assert!(discord(pk, "1700000000", br#"{"type":1}"#, sig));
        assert!(!discord(pk, "1700000001", br#"{"type":1}"#, sig), "another timestamp");
        assert!(!discord(pk, "1700000000", br#"{"type":2}"#, sig), "another body");
        assert!(!discord(pk, "1700000000", br#"{"type":1}"#, "00"), "a short signature");
        assert!(!discord("zz", "1700000000", br#"{"type":1}"#, sig), "not a key");
    }

    #[test]
    fn twilio_matches_twilios_documented_example() {
        // Twilio's documented example, also Chat SDK's test ("matches Twilio's documented form signature example").
        let params = [("CallSid", "CA1234567890ABCDE"), ("Caller", "+12349013030"), ("Digits", "1234"), ("From", "+12349013030"), ("To", "+18005551212")];
        assert!(twilio("12345", "https://mycompany.com/myapp", &params, "3KI2uRuYyAdhZIJXcpU0izDUzWI="));
        assert!(!twilio("12345", "https://mycompany.com/other", &params, "3KI2uRuYyAdhZIJXcpU0izDUzWI="));
        assert!(!twilio("54321", "https://mycompany.com/myapp", &params, "3KI2uRuYyAdhZIJXcpU0izDUzWI="));
        // Chat SDK's base string tests: sorted by name, then by value.
        assert_eq!(
            twilio_base("https://example.com/twilio", &[("To", "+15550000002"), ("From", "+15550000001"), ("Body", "hello")]),
            "https://example.com/twilioBodyhelloFrom+15550000001To+15550000002"
        );
        assert_eq!(
            twilio_base("https://example.com/twilio", &[("MediaUrl", "https://example.com/b.jpg"), ("MediaUrl", "https://example.com/a.jpg")]),
            "https://example.com/twilioMediaUrlhttps://example.com/a.jpgMediaUrlhttps://example.com/b.jpg"
        );
    }

    #[test]
    fn twitch_x_and_linear_signatures() {
        let tw = "sha256=c5b9fdd4f1172a8d885aa015043a8ff3fc380f7ddc7a795ed5128f38eb26c321";
        assert!(twitch("twitch-test-secret", "msg-1", "2023-11-14T22:13:20Z", br#"{"a":1}"#, tw));
        assert!(!twitch("twitch-test-secret", "msg-2", "2023-11-14T22:13:20Z", br#"{"a":1}"#, tw), "another message id");
        assert!(x("x-test-secret", br#"{"a":1}"#, "sha256=OGuV1LMXmGQq8NLVPtIOGVxnb4qCLj8T1n1tGotTHNA="));
        assert!(!x("x-test-secret", br#"{"a":2}"#, "sha256=OGuV1LMXmGQq8NLVPtIOGVxnb4qCLj8T1n1tGotTHNA="));
        assert_eq!(x_crc_response("x-test-secret", "challenge-1"), "sha256=m0hQ6sGhbOmnoR2aNvSeJVI+I5d0qDUs8dpTqQexVRs=");
        let body = br#"{"webhookTimestamp":1700000000000}"#;
        let lin = "a0952df3e4d9f3af62bceb4619258131d06390613fd6c28f5d28096ab7f7d762";
        assert!(linear("linear-test-secret", body, lin, 1700000000000, 1700000030000, 60_000));
        assert!(!linear("linear-test-secret", body, lin, 1700000000000, 1700000090000, 60_000), "older than a minute");
        assert!(!linear("other", body, lin, 1700000000000, 1700000030000, 60_000));
    }

    // Vectors computed independently with Python's hmac module.
    const BODY: &[u8] = br#"{"type":"event_callback"}"#;

    #[test]
    fn slack_accepts_its_signature_and_refuses_a_change_or_an_old_request() {
        let sig = "v0=f53e91bd08ace398fc08afd60fb424962687d6566ad0574fd3283b97f2978449";
        assert!(slack("slack-test-secret", "1700000000", BODY, sig, 1700000100, 300));
        assert!(!slack("slack-test-secret", "1700000000", b"{}", sig, 1700000100, 300), "another body");
        assert!(!slack("other-secret", "1700000000", BODY, sig, 1700000100, 300), "another secret");
        assert!(!slack("slack-test-secret", "1700000000", BODY, sig, 1700001000, 300), "too old: a replay");
        assert!(!slack("slack-test-secret", "1700000000", BODY, "v0=zz", 1700000100, 300));
    }

    #[test]
    fn meta_and_github_signatures_and_the_handshake() {
        let sig = "sha256=6b846c264ee91002e0f4645fd4e5f026fe2a62d3e9678d3f675c97f3c9052cfb";
        assert!(sha256_header("app-test-secret", BODY, sig));
        assert!(!sha256_header("app-test-secret", b"tampered", sig));
        assert!(!sha256_header("app-test-secret", BODY, "sha1=abc"));
        assert_eq!(meta_handshake("subscribe", "mine", "12345", "mine"), Some("12345"));
        assert_eq!(meta_handshake("subscribe", "guess", "12345", "mine"), None);
        assert_eq!(meta_handshake("subscribe", "", "12345", ""), None, "an empty token is never accepted");
    }

    #[test]
    fn standard_webhooks_accept_one_of_several_signatures() {
        let good = "v1,bfRYZs5kNfdUYyZoFF9/OdDCKiYtj5H44MycOBH0bFY=";
        assert!(standard_webhooks(b"standard-test-key", "msg_1", "1700000000", BODY, good, 1700000010, 300));
        assert!(standard_webhooks(b"standard-test-key", "msg_1", "1700000000", BODY, &format!("v1,AAAA {good}"), 1700000010, 300), "rotation: two signatures");
        assert!(!standard_webhooks(b"standard-test-key", "msg_2", "1700000000", BODY, good, 1700000010, 300), "another id");
        assert!(!standard_webhooks(b"standard-test-key", "msg_1", "1700000000", BODY, good, 1700009999, 300), "too old");
    }
}
