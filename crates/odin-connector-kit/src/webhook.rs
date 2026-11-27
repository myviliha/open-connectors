//! Webhook signature checks, as providers sign their events. Every comparison is constant-time (through `hmac`'s `verify_slice`).
//! Ported from Vercel's Chat SDK adapters (MIT, see NOTICE): Slack (`adapter-slack/src/webhook/verify.ts`), Meta for WhatsApp and
//! the same `X-Hub-Signature-256` scheme GitHub uses (`adapter-shared/src/meta.ts`), Standard Webhooks for GitLab
//! (`adapter-gitlab/src/index.ts`), and Notion (`adapter-notion/src/utils.ts`).
use base64::Engine;
use hmac::{Hmac, Mac};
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

#[cfg(test)]
mod tests {
    use super::*;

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
