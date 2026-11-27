//! GitHub (REST API) with the person's token: pull requests and issue comments. GitHub asks for a User-Agent, its JSON media
//! type and an API version on every request. A pull request's conversation is its issue's comments.
use crate::{json_of, number, text, unknown, Ctx, Error};
use serde_json::{json, Value};

const API: &str = "https://api.github.com";

/// `owner/name`, each part GitHub's allowed characters; nothing that could leave the repository's path.
fn repo(v: &str) -> Result<&str, Error> {
    let ok = |p: &str| !p.is_empty() && p != "." && p != ".." && p.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    match v.split_once('/') {
        Some((o, n)) if ok(o) && ok(n) => Ok(v),
        _ => Err(Error::Input("repository is owner/name, such as acme/website".into())),
    }
}

fn req(ctx: &Ctx, m: reqwest::Method, path: &str) -> reqwest::RequestBuilder {
    ctx.http
        .request(m, ctx.url(API, path))
        .bearer_auth(&ctx.token)
        .header("accept", "application/vnd.github+json")
        .header("x-github-api-version", "2022-11-28")
        .header("user-agent", "odin-open-connectors")
}

pub async fn run(ctx: &Ctx, action: &str, input: &Value) -> Result<Value, Error> {
    use reqwest::Method;
    match action {
        "list_pull_requests" => {
            let r = repo(text(input, "repository")?)?;
            let rows = json_of(req(ctx, Method::GET, &format!("/repos/{r}/pulls")).query(&[("state", "open"), ("per_page", "50")])).await?;
            Ok(json!(rows
                .as_array()
                .cloned()
                .unwrap_or_default()
                .iter()
                .map(|p| json!({ "number": p["number"], "title": p["title"], "author": p.pointer("/user/login"), "from": p.pointer("/head/ref"), "into": p.pointer("/base/ref"), "url": p["html_url"] }))
                .collect::<Vec<_>>()))
        }
        "read_pull_request" => {
            let (r, n) = (repo(text(input, "repository")?)?, number(input, "number")?);
            let p = json_of(req(ctx, Method::GET, &format!("/repos/{r}/pulls/{n}"))).await?;
            let comments = json_of(req(ctx, Method::GET, &format!("/repos/{r}/issues/{n}/comments")).query(&[("per_page", "50")])).await?;
            Ok(json!({
                "number": p["number"], "title": p["title"], "description": p["body"], "state": p["state"], "author": p.pointer("/user/login"), "url": p["html_url"],
                "comments": comments.as_array().cloned().unwrap_or_default().iter().map(|c| json!({ "author": c.pointer("/user/login"), "body": c["body"], "at": c["created_at"] })).collect::<Vec<_>>(),
            }))
        }
        "comment_on_pull_request" | "comment_on_issue" => {
            let (r, n) = (repo(text(input, "repository")?)?, number(input, "number")?);
            let c = json_of(req(ctx, Method::POST, &format!("/repos/{r}/issues/{n}/comments")).json(&json!({ "body": text(input, "body")? }))).await?;
            Ok(json!({ "posted": true, "id": c["id"], "url": c["html_url"] }))
        }
        other => Err(unknown("github", other)),
    }
}
