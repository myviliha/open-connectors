//! Every action against a local mock of its provider: the request it sends (method, path, the person's token, the body) and how
//! it reads the provider's answer, including refusals. Response bodies follow each provider's documented shape.
use base64::Engine;
use odin_connectors::{run, Ctx, Error, IMPLEMENTED};
use serde_json::{json, Value};
use wiremock::matchers::{body_partial_json, header, method, path, query_param};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

const TOKEN: &str = "person-test-token";

async fn ctx() -> (MockServer, Ctx) {
    let server = MockServer::start().await;
    let c = Ctx::new(TOKEN).with_base(server.uri());
    (server, c)
}

fn bearer() -> wiremock::matchers::HeaderExactMatcher {
    header("authorization", format!("Bearer {TOKEN}").as_str())
}

#[test]
fn every_manifest_action_of_an_implemented_connector_is_implemented() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../connectors");
    for (id, actions) in IMPLEMENTED {
        let m: Value = serde_json::from_str(&std::fs::read_to_string(format!("{root}/{id}/manifest.json")).unwrap()).unwrap();
        let mut declared: Vec<&str> = m["actions"].as_array().unwrap().iter().map(|a| a["name"].as_str().unwrap()).collect();
        let mut done = actions.to_vec();
        declared.sort();
        done.sort();
        assert_eq!(declared, done, "{id}: the manifest's actions and the implemented ones differ");
    }
}

#[tokio::test]
async fn slack_searches_and_posts_and_reads_its_ok_false() {
    let (s, c) = ctx().await;
    Mock::given(method("GET"))
        .and(path("/search.messages"))
        .and(query_param("query", "invoice"))
        .and(bearer())
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "ok": true, "messages": { "matches": [
            { "text": "Invoice 42 is paid", "username": "ivy", "channel": { "id": "C1", "name": "finance" }, "ts": "1700000000.000100", "permalink": "https://acme.slack.com/archives/C1/p1700000000000100" }
        ] } })))
        .mount(&s)
        .await;
    let found = run(&c, "slack", "search_messages", &json!({ "query": "invoice" })).await.unwrap();
    assert_eq!(found[0]["text"], "Invoice 42 is paid");
    assert_eq!(found[0]["channel"], "finance");
    assert_eq!(found[0]["user"], "ivy");

    Mock::given(method("POST"))
        .and(path("/chat.postMessage"))
        .and(bearer())
        .and(body_partial_json(json!({ "channel": "C1", "text": "Approved" })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "ok": true, "channel": "C1", "ts": "1700000001.000200" })))
        .mount(&s)
        .await;
    let posted = run(&c, "slack", "post_message", &json!({ "channel": "C1", "body": "Approved" })).await.unwrap();
    assert_eq!(posted["ts"], "1700000001.000200");

    let (s2, c2) = ctx().await;
    Mock::given(path("/chat.postMessage"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "ok": false, "error": "channel_not_found" })))
        .mount(&s2)
        .await;
    match run(&c2, "slack", "post_message", &json!({ "channel": "nope", "body": "x" })).await {
        Err(Error::Provider { message, .. }) => assert_eq!(message, "channel_not_found"),
        other => panic!("expected Slack's refusal, got {other:?}"),
    }
    assert!(matches!(run(&c2, "slack", "post_message", &json!({ "channel": "C1" })).await, Err(Error::Input(_))), "the body is required");
}

#[tokio::test]
async fn teams_searches_through_graph_and_posts_to_a_chat() {
    let (s, c) = ctx().await;
    Mock::given(method("POST"))
        .and(path("/search/query"))
        .and(bearer())
        .and(body_partial_json(json!({ "requests": [{ "entityTypes": ["chatMessage"], "query": { "queryString": "roadmap" } }] })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "value": [{ "hitsContainers": [{ "hits": [
            { "summary": "The <c0>roadmap</c0> review is Friday", "resource": { "id": "m1", "chatId": "19:abc@thread.v2", "createdDateTime": "2026-11-20T09:00:00Z", "from": { "emailAddress": { "name": "Sam Baker" } } } }
        ] }] }] })))
        .mount(&s)
        .await;
    let found = run(&c, "teams", "search_messages", &json!({ "query": "roadmap" })).await.unwrap();
    assert_eq!(found[0]["chat"], "19:abc@thread.v2");
    assert_eq!(found[0]["from"], "Sam Baker");

    // The chat id is percent-encoded in the path (it holds ':' and '@').
    Mock::given(method("POST"))
        .and(path("/chats/19%3Aabc%40thread.v2/messages"))
        .and(bearer())
        .and(body_partial_json(json!({ "body": { "content": "On it" } })))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({ "id": "m2", "webUrl": "https://teams.microsoft.com/l/message/m2" })))
        .mount(&s)
        .await;
    let posted = run(&c, "teams", "post_message", &json!({ "chat": "19:abc@thread.v2", "body": "On it" })).await.unwrap();
    assert_eq!(posted["id"], "m2");

    let (s2, c2) = ctx().await;
    Mock::given(path("/search/query"))
        .respond_with(ResponseTemplate::new(403).set_body_json(json!({ "error": { "code": "Forbidden", "message": "Missing scope Chat.Read" } })))
        .mount(&s2)
        .await;
    match run(&c2, "teams", "search_messages", &json!({ "query": "x" })).await {
        Err(Error::Provider { status, message }) => assert_eq!((status, message.as_str()), (403, "Missing scope Chat.Read")),
        other => panic!("expected Graph's refusal, got {other:?}"),
    }
}

fn decoded_raw(req: &Request) -> String {
    let body: Value = serde_json::from_slice(&req.body).unwrap();
    String::from_utf8(base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(body["raw"].as_str().unwrap()).unwrap()).unwrap()
}

#[tokio::test]
async fn gmail_searches_reads_replies_in_the_thread_and_sends() {
    let (s, c) = ctx().await;
    Mock::given(method("GET"))
        .and(path("/messages"))
        .and(query_param("q", "from:bank"))
        .and(bearer())
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "messages": [{ "id": "g1", "threadId": "t1" }], "resultSizeEstimate": 1 })))
        .mount(&s)
        .await;
    let found = run(&c, "gmail", "search_mail", &json!({ "query": "from:bank" })).await.unwrap();
    assert_eq!(found, json!([{ "id": "g1", "thread": "t1" }]));

    let body = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode("The statement is attached.");
    let headers = json!([
        { "name": "From", "value": "Bank <statements@bank.example>" }, { "name": "To", "value": "fin@acme.example" },
        { "name": "Subject", "value": "October statement" }, { "name": "Message-ID", "value": "<abc@bank.example>" }, { "name": "Date", "value": "Mon, 2 Nov 2026 09:00:00 +0000" }
    ]);
    let message = json!({ "id": "g1", "threadId": "t1", "snippet": "The statement", "payload": { "mimeType": "multipart/alternative", "headers": headers,
        "parts": [{ "mimeType": "text/html", "body": { "data": "PGI-" } }, { "mimeType": "text/plain", "body": { "data": body } }] } });
    Mock::given(method("GET")).and(path("/messages/g1")).and(bearer()).respond_with(ResponseTemplate::new(200).set_body_json(message)).mount(&s).await;
    let read = run(&c, "gmail", "read_message", &json!({ "id": "g1" })).await.unwrap();
    assert_eq!(read["subject"], "October statement");
    assert_eq!(read["body"], "The statement is attached.");

    Mock::given(method("POST"))
        .and(path("/messages/send"))
        .and(bearer())
        .and(body_partial_json(json!({ "threadId": "t1" })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "id": "g2", "threadId": "t1" })))
        .mount(&s)
        .await;
    let sent = run(&c, "gmail", "send_reply", &json!({ "id": "g1", "body": "Thanks, received." })).await.unwrap();
    assert_eq!(sent["thread"], "t1");
    let reqs = s.received_requests().await.unwrap();
    let raw = decoded_raw(reqs.iter().rfind(|r| r.url.path() == "/messages/send").unwrap());
    assert!(raw.contains("To: Bank <statements@bank.example>\r\n"), "{raw}");
    assert!(raw.contains("Subject: Re: October statement\r\n"));
    assert!(raw.contains("In-Reply-To: <abc@bank.example>\r\n"));
    assert!(raw.ends_with("\r\n\r\nThanks, received."));

    let (s2, c2) = ctx().await;
    Mock::given(path("/messages/send")).respond_with(ResponseTemplate::new(200).set_body_json(json!({ "id": "g3", "threadId": "t3" }))).mount(&s2).await;
    run(&c2, "gmail", "send_mail", &json!({ "to": "ivy@acme.example", "subject": "Hello", "body": "Hi Ivy" })).await.unwrap();
    let raw = decoded_raw(&s2.received_requests().await.unwrap()[0]);
    assert!(raw.starts_with("To: ivy@acme.example\r\nSubject: Hello\r\n"), "{raw}");
    assert!(
        matches!(
            run(&c2, "gmail", "send_mail", &json!({ "to": "ivy@acme.example\r\nBcc: spy@evil.example", "subject": "Hi", "body": "x" })).await,
            Err(Error::Input(_))
        ),
        "a header cannot be smuggled in through a line break"
    );
}

#[tokio::test]
async fn google_chat_lists_a_space_filters_by_words_and_posts() {
    let (s, c) = ctx().await;
    Mock::given(method("GET"))
        .and(path("/spaces/AAAA1/messages"))
        .and(bearer())
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "messages": [
            { "name": "spaces/AAAA1/messages/m1", "text": "Launch moves to Tuesday", "createTime": "2026-11-26T10:00:00Z", "sender": { "displayName": "Gus Ward" }, "thread": { "name": "spaces/AAAA1/threads/t1" } },
            { "name": "spaces/AAAA1/messages/m2", "text": "Lunch?", "createTime": "2026-11-26T11:00:00Z", "sender": { "displayName": "Ivy Chen" } }
        ] })))
        .mount(&s)
        .await;
    let all = run(&c, "google-chat", "list_messages", &json!({ "space": "AAAA1" })).await.unwrap();
    assert_eq!(all.as_array().unwrap().len(), 2);
    let some = run(&c, "google-chat", "list_messages", &json!({ "space": "spaces/AAAA1", "query": "launch" })).await.unwrap();
    assert_eq!(some.as_array().unwrap().len(), 1);
    assert_eq!(some[0]["sender"], "Gus Ward");

    Mock::given(method("POST"))
        .and(path("/spaces/AAAA1/messages"))
        .and(bearer())
        .and(body_partial_json(json!({ "text": "Noted" })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({ "name": "spaces/AAAA1/messages/m3" })))
        .mount(&s)
        .await;
    assert_eq!(run(&c, "google-chat", "post_message", &json!({ "space": "AAAA1", "body": "Noted" })).await.unwrap()["name"], "spaces/AAAA1/messages/m3");
    assert!(matches!(run(&c, "google-chat", "post_message", &json!({ "space": "../users/me", "body": "x" })).await, Err(Error::Input(_))), "only a space id");
}

#[tokio::test]
async fn whatsapp_sends_from_the_business_number_and_needs_its_setting() {
    let (s, c) = ctx().await;
    let c = c.with_setting("phone_number_id", "1098765");
    Mock::given(method("POST"))
        .and(path("/1098765/messages"))
        .and(bearer())
        .and(body_partial_json(json!({ "messaging_product": "whatsapp", "to": "6591234567", "type": "text", "text": { "body": "Your order shipped" } })))
        .respond_with(ResponseTemplate::new(200).set_body_json(
            json!({ "messaging_product": "whatsapp", "contacts": [{ "input": "6591234567", "wa_id": "6591234567" }], "messages": [{ "id": "wamid.HBg" }] }),
        ))
        .mount(&s)
        .await;
    let sent = run(&c, "whatsapp-business", "send_message", &json!({ "to": "+65 9123 4567", "body": "Your order shipped" })).await.unwrap();
    assert_eq!(sent["id"], "wamid.HBg");

    let (s2, c2) = ctx().await;
    let c2 = c2.with_setting("phone_number_id", "1098765");
    Mock::given(path("/1098765/messages"))
        .respond_with(ResponseTemplate::new(400).set_body_json(json!({ "error": { "message": "Re-engagement message", "code": 131047 } })))
        .mount(&s2)
        .await;
    match run(&c2, "whatsapp-business", "send_message", &json!({ "to": "6591234567", "body": "Hi" })).await {
        Err(Error::Provider { status, message }) => {
            assert_eq!((status, message.as_str()), (400, "Re-engagement message"), "outside the 24 hour window, in Meta's words")
        }
        other => panic!("expected Meta's refusal, got {other:?}"),
    }
    let (_s3, c3) = ctx().await;
    assert!(matches!(run(&c3, "whatsapp-business", "send_message", &json!({ "to": "6591234567", "body": "Hi" })).await, Err(Error::Setting(_))));
}

#[tokio::test]
async fn an_unknown_connector_or_action_is_refused_plainly() {
    let (_s, c) = ctx().await;
    assert!(matches!(run(&c, "myspace", "post", &json!({})).await, Err(Error::Unknown(_))));
    assert!(matches!(run(&c, "slack", "delete_workspace", &json!({})).await, Err(Error::Unknown(_))));
}
