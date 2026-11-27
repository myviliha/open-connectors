//! Notion (API version 2022-06-28) with the connection's token: it reaches only the pages shared with the connection. Search
//! pages, read a page's text and discussion, comment.
use crate::{json_of, text, unknown, Ctx, Error};
use serde_json::{json, Value};

const API: &str = "https://api.notion.com/v1";

fn req(ctx: &Ctx, m: reqwest::Method, path: &str) -> reqwest::RequestBuilder {
    ctx.http.request(m, ctx.url(API, path)).bearer_auth(&ctx.token).header("notion-version", "2022-06-28")
}

fn plain(rich: &Value) -> String {
    rich.as_array().map(|r| r.iter().filter_map(|t| t["plain_text"].as_str()).collect::<String>()).unwrap_or_default()
}

/// A page's title: its one property of type `title`.
fn title(page: &Value) -> String {
    page["properties"].as_object().and_then(|ps| ps.values().find(|p| p["type"] == "title")).map(|p| plain(&p["title"])).unwrap_or_default()
}

/// A Notion id (32 hex digits, with or without hyphens).
fn page_id(v: &str) -> Result<String, Error> {
    let hex: String = v.chars().filter(|c| *c != '-').collect();
    if hex.len() != 32 || !hex.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(Error::Input("page is a Notion page id (32 hex digits)".into()));
    }
    Ok(hex)
}

pub async fn run(ctx: &Ctx, action: &str, input: &Value) -> Result<Value, Error> {
    use reqwest::Method;
    match action {
        "search_pages" => {
            let body = json_of(
                req(ctx, Method::POST, "/search")
                    .json(&json!({ "query": text(input, "query")?, "filter": { "property": "object", "value": "page" }, "page_size": 20 })),
            )
            .await?;
            Ok(json!(body["results"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .iter()
                .map(|p| json!({ "page": p["id"], "title": title(p), "url": p["url"], "edited": p["last_edited_time"] }))
                .collect::<Vec<_>>()))
        }
        "read_page" => {
            let id = page_id(text(input, "page")?)?;
            let page = json_of(req(ctx, Method::GET, &format!("/pages/{id}"))).await?;
            let blocks = json_of(req(ctx, Method::GET, &format!("/blocks/{id}/children")).query(&[("page_size", "100")])).await?;
            let comments = json_of(req(ctx, Method::GET, "/comments").query(&[("block_id", id.as_str())])).await?;
            let text: Vec<String> = blocks["results"]
                .as_array()
                .cloned()
                .unwrap_or_default()
                .iter()
                .filter_map(|b| b["type"].as_str().map(|t| plain(&b[t]["rich_text"])))
                .filter(|t| !t.is_empty())
                .collect();
            Ok(json!({
                "page": page["id"], "title": title(&page), "url": page["url"], "text": text.join("\n"),
                "comments": comments["results"].as_array().cloned().unwrap_or_default().iter().map(|c| json!({ "text": plain(&c["rich_text"]), "at": c["created_time"], "discussion": c["discussion_id"] })).collect::<Vec<_>>(),
            }))
        }
        "comment_on_page" => {
            let id = page_id(text(input, "page")?)?;
            let c = json_of(
                req(ctx, Method::POST, "/comments")
                    .json(&json!({ "parent": { "page_id": id }, "rich_text": [{ "text": { "content": text(input, "body")? } }] })),
            )
            .await?;
            Ok(json!({ "posted": true, "id": c["id"], "discussion": c["discussion_id"] }))
        }
        other => Err(unknown("notion", other)),
    }
}
