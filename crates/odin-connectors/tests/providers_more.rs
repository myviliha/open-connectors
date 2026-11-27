//! GitHub, GitLab, Linear, Notion, Discord, Telegram, X, Messenger, Instagram, Twilio and Twitch against local mocks of their
//! APIs: the request each action sends and how it reads the answer, refusals and unsafe input included.
use odin_connectors::{run, Ctx, Error};
use serde_json::json;
use wiremock::matchers::{body_partial_json, body_string_contains, header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

const TOKEN: &str = "person-test-token";

async fn ctx() -> (MockServer, Ctx) {
    let server = MockServer::start().await;
    let c = Ctx::new(TOKEN).with_base(server.uri());
    (server, c)
}

fn bearer() -> wiremock::matchers::HeaderExactMatcher {
    header("authorization", format!("Bearer {TOKEN}").as_str())
}

fn ok(body: serde_json::Value) -> ResponseTemplate {
    ResponseTemplate::new(200).set_body_json(body)
}

#[tokio::test]
async fn github_lists_reads_and_comments_with_its_headers() {
    let (s, c) = ctx().await;
    Mock::given(method("GET"))
        .and(path("/repos/acme/web/pulls"))
        .and(bearer())
        .and(header("x-github-api-version", "2022-11-28"))
        .and(header("user-agent", "odin-open-connectors"))
        .respond_with(ok(json!([{ "number": 7, "title": "Fix login", "user": { "login": "ivy" }, "head": { "ref": "fix/login" }, "base": { "ref": "develop" }, "html_url": "https://github.com/acme/web/pull/7" }])))
        .mount(&s)
        .await;
    let prs = run(&c, "github", "list_pull_requests", &json!({ "repository": "acme/web" })).await.unwrap();
    assert_eq!((prs[0]["number"].as_u64(), prs[0]["author"].as_str()), (Some(7), Some("ivy")));

    Mock::given(method("GET"))
        .and(path("/repos/acme/web/pulls/7"))
        .respond_with(ok(json!({ "number": 7, "title": "Fix login", "body": "Closes #3", "state": "open", "user": { "login": "ivy" } })))
        .mount(&s)
        .await;
    Mock::given(method("GET"))
        .and(path("/repos/acme/web/issues/7/comments"))
        .respond_with(ok(json!([{ "user": { "login": "sam" }, "body": "LGTM", "created_at": "2026-11-27T01:00:00Z" }])))
        .mount(&s)
        .await;
    let pr = run(&c, "github", "read_pull_request", &json!({ "repository": "acme/web", "number": 7 })).await.unwrap();
    assert_eq!(pr["comments"][0]["body"], "LGTM");

    Mock::given(method("POST"))
        .and(path("/repos/acme/web/issues/7/comments"))
        .and(body_partial_json(json!({ "body": "Thanks" })))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({ "id": 99, "html_url": "https://github.com/acme/web/pull/7#issuecomment-99" })))
        .mount(&s)
        .await;
    assert_eq!(run(&c, "github", "comment_on_pull_request", &json!({ "repository": "acme/web", "number": "#7", "body": "Thanks" })).await.unwrap()["id"], 99);
    assert!(matches!(run(&c, "github", "list_pull_requests", &json!({ "repository": "../../user" })).await, Err(Error::Input(_))), "no path escape");
}

#[tokio::test]
async fn gitlab_works_on_the_company_host_and_comments() {
    let (s, c) = ctx().await;
    let c = c.with_setting("host", "git.example.com");
    Mock::given(method("GET"))
        .and(path("/projects/acme%2Fweb/merge_requests"))
        .and(query_param("state", "opened"))
        .and(bearer())
        .respond_with(ok(json!([{ "iid": 12, "title": "Billing", "author": { "username": "fin" }, "source_branch": "feat/billing", "target_branch": "develop", "web_url": "https://git.example.com/acme/web/-/merge_requests/12" }])))
        .mount(&s)
        .await;
    let mrs = run(&c, "gitlab", "list_merge_requests", &json!({ "project": "acme/web" })).await.unwrap();
    assert_eq!(mrs[0]["iid"], 12);
    Mock::given(method("POST"))
        .and(path("/projects/acme%2Fweb/merge_requests/12/notes"))
        .and(body_partial_json(json!({ "body": "Approved" })))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({ "id": 5 })))
        .mount(&s)
        .await;
    assert_eq!(run(&c, "gitlab", "comment_on_merge_request", &json!({ "project": "acme/web", "iid": 12, "body": "Approved" })).await.unwrap()["note"], 5);
    let bad = Ctx::new(TOKEN).with_setting("host", "evil.example/@x");
    assert!(matches!(run(&bad, "gitlab", "list_merge_requests", &json!({ "project": "a/b" })).await, Err(Error::Setting(_))), "the host is a host name only");
}

#[tokio::test]
async fn linear_uses_variables_reads_errors_and_comments_on_the_resolved_issue() {
    let (s, c) = ctx().await;
    Mock::given(method("POST"))
        .and(path("/"))
        .and(body_string_contains("searchIssues"))
        .and(body_partial_json(json!({ "variables": { "q": "login bug" } })))
        .and(bearer())
        .respond_with(ok(json!({ "data": { "searchIssues": { "nodes": [{ "identifier": "ENG-12", "title": "Login bug", "url": "https://linear.app/acme/issue/ENG-12", "state": { "name": "Todo" }, "assignee": null }] } } })))
        .mount(&s)
        .await;
    let found = run(&c, "linear", "search_issues", &json!({ "query": "login bug" })).await.unwrap();
    assert_eq!(found[0]["issue"], "ENG-12");

    Mock::given(body_string_contains("issue(id: $id) { id }")).respond_with(ok(json!({ "data": { "issue": { "id": "3f1c-uuid" } } }))).mount(&s).await;
    Mock::given(body_string_contains("commentCreate"))
        .and(body_partial_json(json!({ "variables": { "id": "3f1c-uuid", "b": "Fixed in !12" } })))
        .respond_with(ok(
            json!({ "data": { "commentCreate": { "success": true, "comment": { "id": "c1", "url": "https://linear.app/acme/issue/ENG-12#comment-c1" } } } }),
        ))
        .mount(&s)
        .await;
    assert_eq!(run(&c, "linear", "comment_on_issue", &json!({ "issue": "ENG-12", "body": "Fixed in !12" })).await.unwrap()["posted"], true);

    let (s2, c2) = ctx().await;
    Mock::given(path("/")).respond_with(ok(json!({ "errors": [{ "message": "Entity not found: Issue" }] }))).mount(&s2).await;
    match run(&c2, "linear", "read_issue", &json!({ "issue": "ENG-999" })).await {
        Err(Error::Provider { message, .. }) => assert_eq!(message, "Entity not found: Issue"),
        other => panic!("expected Linear's GraphQL error, got {other:?}"),
    }
}

#[tokio::test]
async fn notion_searches_reads_text_and_comments_with_its_version() {
    let (s, c) = ctx().await;
    let page = "1429989fe8ac4effbc8f57f56486db54";
    Mock::given(method("POST"))
        .and(path("/search"))
        .and(header("notion-version", "2022-06-28"))
        .and(body_partial_json(json!({ "query": "pricing", "filter": { "value": "page" } })))
        .respond_with(ok(json!({ "results": [{ "id": page, "url": "https://www.notion.so/Pricing-1429", "properties": { "Name": { "type": "title", "title": [{ "plain_text": "Pricing" }] } } }] })))
        .mount(&s)
        .await;
    assert_eq!(run(&c, "notion", "search_pages", &json!({ "query": "pricing" })).await.unwrap()[0]["title"], "Pricing");

    Mock::given(method("GET"))
        .and(path(format!("/pages/{page}")))
        .respond_with(ok(json!({ "id": page, "properties": { "title": { "type": "title", "title": [{ "plain_text": "Pricing" }] } } })))
        .mount(&s)
        .await;
    Mock::given(method("GET"))
        .and(path(format!("/blocks/{page}/children")))
        .respond_with(ok(json!({ "results": [{ "type": "paragraph", "paragraph": { "rich_text": [{ "plain_text": "Team is $24 per user." }] } }, { "type": "divider", "divider": {} }] })))
        .mount(&s)
        .await;
    Mock::given(method("GET"))
        .and(path("/comments"))
        .and(query_param("block_id", page))
        .respond_with(ok(json!({ "results": [{ "rich_text": [{ "plain_text": "Agreed" }], "discussion_id": "d1" }] })))
        .mount(&s)
        .await;
    let read = run(&c, "notion", "read_page", &json!({ "page": "1429989f-e8ac-4eff-bc8f-57f56486db54" })).await.unwrap();
    assert_eq!(read["text"], "Team is $24 per user.");
    assert_eq!(read["comments"][0]["text"], "Agreed");
    assert!(matches!(run(&c, "notion", "read_page", &json!({ "page": "../users" })).await, Err(Error::Input(_))));
}

#[tokio::test]
async fn discord_reads_and_posts_as_the_bot_without_pinging_everyone() {
    let (s, c) = ctx().await;
    let bot = format!("Bot {TOKEN}");
    Mock::given(method("GET"))
        .and(path("/channels/1100/messages"))
        .and(header("authorization", bot.as_str()))
        .and(query_param("limit", "10"))
        .respond_with(ok(json!([{ "id": "1", "content": "Deploy done", "author": { "username": "eric" }, "timestamp": "2026-11-27T02:00:00Z" }])))
        .mount(&s)
        .await;
    assert_eq!(run(&c, "discord", "read_channel_messages", &json!({ "channel": "1100", "limit": 10 })).await.unwrap()[0]["author"], "eric");
    Mock::given(method("POST"))
        .and(path("/channels/1100/messages"))
        .and(body_partial_json(json!({ "content": "Thanks", "allowed_mentions": { "parse": [] } })))
        .respond_with(ok(json!({ "id": "2" })))
        .mount(&s)
        .await;
    assert_eq!(run(&c, "discord", "send_message", &json!({ "channel": "1100", "body": "Thanks" })).await.unwrap()["id"], "2");
    assert!(matches!(run(&c, "discord", "send_message", &json!({ "channel": "general", "body": "x" })).await, Err(Error::Input(_))));
}

#[tokio::test]
async fn telegram_sends_replies_and_reads_its_refusal() {
    let (s, c) = ctx().await;
    let p = format!("/bot{TOKEN}/sendMessage");
    Mock::given(method("POST"))
        .and(path(p.as_str()))
        .and(body_partial_json(json!({ "chat_id": "-100123", "text": "On it", "reply_parameters": { "message_id": 55 } })))
        .respond_with(ok(json!({ "ok": true, "result": { "message_id": 56 } })))
        .mount(&s)
        .await;
    assert_eq!(run(&c, "telegram", "reply_to_message", &json!({ "chat": "-100123", "message": 55, "body": "On it" })).await.unwrap()["message"], 56);
    let (s2, c2) = ctx().await;
    Mock::given(path(p.as_str()))
        .respond_with(
            ResponseTemplate::new(403).set_body_json(json!({ "ok": false, "error_code": 403, "description": "Forbidden: bot was blocked by the user" })),
        )
        .mount(&s2)
        .await;
    match run(&c2, "telegram", "send_message", &json!({ "chat": "42", "body": "Hi" })).await {
        Err(Error::Provider { status, message }) => assert_eq!((status, message.as_str()), (403, "Forbidden: bot was blocked by the user")),
        other => panic!("expected Telegram's refusal, got {other:?}"),
    }
}

#[tokio::test]
async fn x_finds_mentions_dms_by_username_and_replies() {
    let (s, c) = ctx().await;
    Mock::given(method("GET")).and(path("/users/me")).and(bearer()).respond_with(ok(json!({ "data": { "id": "100", "username": "acme" } }))).mount(&s).await;
    Mock::given(method("GET"))
        .and(path("/users/100/mentions"))
        .respond_with(ok(
            json!({ "data": [{ "id": "9001", "text": "@acme the invoice link is broken", "author_id": "200" }, { "id": "9002", "text": "@acme love it" }] }),
        ))
        .mount(&s)
        .await;
    let found = run(&c, "x", "search_mentions", &json!({ "query": "invoice" })).await.unwrap();
    assert_eq!(found.as_array().unwrap().len(), 1);
    Mock::given(method("GET")).and(path("/users/by/username/ivy_chen")).respond_with(ok(json!({ "data": { "id": "200" } }))).mount(&s).await;
    Mock::given(method("POST"))
        .and(path("/dm_conversations/with/200/messages"))
        .and(body_partial_json(json!({ "text": "Fixed now" })))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({ "data": { "dm_event_id": "e1" } })))
        .mount(&s)
        .await;
    assert_eq!(run(&c, "x", "send_direct_message", &json!({ "to": "@ivy_chen", "body": "Fixed now" })).await.unwrap()["event"], "e1");
    Mock::given(method("POST"))
        .and(path("/tweets"))
        .and(body_partial_json(json!({ "reply": { "in_reply_to_tweet_id": "9001" } })))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({ "data": { "id": "9003" } })))
        .mount(&s)
        .await;
    assert_eq!(run(&c, "x", "reply_to_post", &json!({ "post": "9001", "body": "Fixed, thanks" })).await.unwrap()["post"], "9003");
    assert!(matches!(run(&c, "x", "send_direct_message", &json!({ "to": "../me", "body": "x" })).await, Err(Error::Input(_))));
}

#[tokio::test]
async fn messenger_and_instagram_list_and_answer_on_metas_send_api() {
    for (id, typ) in [("messenger", Some("RESPONSE")), ("instagram", None)] {
        let (s, c) = ctx().await;
        Mock::given(method("GET"))
            .and(path("/me/conversations"))
            .and(query_param("platform", id))
            .and(bearer())
            .respond_with(ok(json!({ "data": [{ "id": "t_1", "updated_time": "2026-11-27T03:00:00+0000", "participants": { "data": [{ "id": "5551", "name": "Lan" }] }, "messages": { "data": [{ "message": "Is it in stock?" }] } }] })))
            .mount(&s)
            .await;
        let convs = run(&c, id, "list_conversations", &json!({})).await.unwrap();
        assert_eq!(convs[0]["last"], "Is it in stock?", "{id}");
        let mut expect = json!({ "recipient": { "id": "5551" }, "message": { "text": "Yes, in stock" } });
        if let Some(t) = typ {
            expect["messaging_type"] = json!(t);
        }
        Mock::given(method("POST"))
            .and(path("/me/messages"))
            .and(body_partial_json(expect))
            .respond_with(ok(json!({ "recipient_id": "5551", "message_id": "m_1" })))
            .mount(&s)
            .await;
        assert_eq!(run(&c, id, "send_message", &json!({ "to": "5551", "body": "Yes, in stock" })).await.unwrap()["message"], "m_1", "{id}");
    }
}

#[tokio::test]
async fn twilio_lists_both_directions_and_sends_a_form_with_basic_auth() {
    let (s, c) = ctx().await;
    let c = c.with_setting("account_sid", "AC0123456789abcdef0123456789abcdef").with_setting("phone_number", "+15550001111");
    let p = "/Accounts/AC0123456789abcdef0123456789abcdef/Messages.json";
    let basic = "Basic QUMwMTIzNDU2Nzg5YWJjZGVmMDEyMzQ1Njc4OWFiY2RlZjpwZXJzb24tdGVzdC10b2tlbg==";
    Mock::given(method("GET"))
        .and(path(p))
        .and(query_param("To", "+6591234567"))
        .and(header("authorization", basic))
        .respond_with(ok(json!({ "messages": [{ "sid": "SM1", "body": "Your code is ready" }] })))
        .mount(&s)
        .await;
    Mock::given(method("GET"))
        .and(path(p))
        .and(query_param("From", "+6591234567"))
        .respond_with(ok(json!({ "messages": [{ "sid": "SM2", "body": "Thanks" }] })))
        .mount(&s)
        .await;
    assert_eq!(run(&c, "twilio", "list_messages", &json!({ "with": "+65 9123 4567" })).await.unwrap().as_array().unwrap().len(), 2);
    Mock::given(method("POST"))
        .and(path(p))
        .and(header("authorization", basic))
        .and(body_string_contains("To=%2B6591234567"))
        .and(body_string_contains("From=%2B15550001111"))
        .respond_with(ResponseTemplate::new(201).set_body_json(json!({ "sid": "SM3", "status": "queued" })))
        .mount(&s)
        .await;
    assert_eq!(run(&c, "twilio", "send_sms", &json!({ "to": "+6591234567", "body": "Shipped" })).await.unwrap()["status"], "queued");
    let bad = Ctx::new(TOKEN).with_setting("account_sid", "../x");
    assert!(matches!(run(&bad, "twilio", "send_sms", &json!({ "to": "+6591234567", "body": "x" })).await, Err(Error::Setting(_))));
}

#[tokio::test]
async fn twitch_looks_up_both_ids_and_reports_a_dropped_message() {
    let (s, c) = ctx().await;
    let c = c.with_setting("client_id", "twitch-client");
    Mock::given(method("GET"))
        .and(path("/users"))
        .and(query_param("login", "acmelive"))
        .and(header("client-id", "twitch-client"))
        .respond_with(ok(json!({ "data": [{ "id": "777" }] })))
        .mount(&s)
        .await;
    Mock::given(method("GET")).and(path("/users")).respond_with(ok(json!({ "data": [{ "id": "111" }] }))).mount(&s).await;
    Mock::given(method("POST"))
        .and(path("/chat/messages"))
        .and(body_partial_json(json!({ "broadcaster_id": "777", "sender_id": "111", "message": "Welcome!" })))
        .respond_with(ok(json!({ "data": [{ "message_id": "abc", "is_sent": true }] })))
        .mount(&s)
        .await;
    assert_eq!(run(&c, "twitch", "send_chat_message", &json!({ "channel": "#AcmeLive", "body": "Welcome!" })).await.unwrap()["id"], "abc");

    let (s2, c2) = ctx().await;
    let c2 = c2.with_setting("client_id", "twitch-client");
    Mock::given(method("GET")).and(path("/users")).respond_with(ok(json!({ "data": [{ "id": "111" }] }))).mount(&s2).await;
    Mock::given(method("POST"))
        .and(path("/chat/messages"))
        .respond_with(ok(json!({ "data": [{ "is_sent": false, "drop_reason": { "message": "Your message is being checked by mods" } }] })))
        .mount(&s2)
        .await;
    match run(&c2, "twitch", "send_chat_message", &json!({ "channel": "acmelive", "body": "x" })).await {
        Err(Error::Provider { message, .. }) => assert_eq!(message, "Your message is being checked by mods"),
        other => panic!("expected Twitch's drop reason, got {other:?}"),
    }
}
