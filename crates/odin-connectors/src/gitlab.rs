//! GitLab (REST API v4) with the person's token, on GitLab.com or the company's own GitLab: the setting `host` (such as
//! `git.example.com`) points it there. Merge requests and their notes, issue notes.
use crate::{json_of, number, text, unknown, Ctx, Error};
use serde_json::{json, Value};

fn api(ctx: &Ctx) -> Result<String, Error> {
    let host = ctx.settings.get("host").map(String::as_str).unwrap_or("gitlab.com");
    if host.is_empty() || !host.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':')) {
        return Err(Error::Setting("host (a host name such as git.example.com)".into()));
    }
    Ok(format!("https://{host}/api/v4"))
}

pub async fn run(ctx: &Ctx, action: &str, input: &Value) -> Result<Value, Error> {
    let base = api(ctx)?;
    let project = crate::teams::enc(text(input, "project")?);
    let get = |path: String| ctx.http.get(ctx.url(&base, &path)).bearer_auth(&ctx.token);
    let post = |path: String, body: Value| ctx.http.post(ctx.url(&base, &path)).bearer_auth(&ctx.token).json(&body);
    match action {
        "list_merge_requests" => {
            let rows = json_of(get(format!("/projects/{project}/merge_requests")).query(&[("state", "opened"), ("per_page", "50")])).await?;
            Ok(json!(rows
                .as_array()
                .cloned()
                .unwrap_or_default()
                .iter()
                .map(|m| json!({ "iid": m["iid"], "title": m["title"], "author": m.pointer("/author/username"), "from": m["source_branch"], "into": m["target_branch"], "url": m["web_url"] }))
                .collect::<Vec<_>>()))
        }
        "read_merge_request" => {
            let iid = number(input, "iid")?;
            let m = json_of(get(format!("/projects/{project}/merge_requests/{iid}"))).await?;
            Ok(
                json!({ "iid": m["iid"], "title": m["title"], "description": m["description"], "state": m["state"], "author": m.pointer("/author/username"), "url": m["web_url"] }),
            )
        }
        "comment_on_merge_request" => {
            let iid = number(input, "iid")?;
            let n = json_of(post(format!("/projects/{project}/merge_requests/{iid}/notes"), json!({ "body": text(input, "body")? }))).await?;
            Ok(json!({ "posted": true, "note": n["id"] }))
        }
        "comment_on_issue" => {
            let iid = number(input, "iid")?;
            let n = json_of(post(format!("/projects/{project}/issues/{iid}/notes"), json!({ "body": text(input, "body")? }))).await?;
            Ok(json!({ "posted": true, "note": n["id"] }))
        }
        other => Err(unknown("gitlab", other)),
    }
}
