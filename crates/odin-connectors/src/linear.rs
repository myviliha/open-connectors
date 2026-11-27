//! Linear (GraphQL API) with the person's token. GraphQL answers 200 with `errors` when it refuses; that is a refusal here.
//! Values always travel as GraphQL variables, never inside the query text.
use crate::{json_of, text, unknown, Ctx, Error};
use serde_json::{json, Value};

const API: &str = "https://api.linear.app/graphql";

async fn gql(ctx: &Ctx, query: &str, variables: Value) -> Result<Value, Error> {
    let body = json_of(ctx.http.post(ctx.url(API, "")).bearer_auth(&ctx.token).json(&json!({ "query": query, "variables": variables }))).await?;
    if let Some(e) = body.pointer("/errors/0/message").and_then(Value::as_str) {
        return Err(Error::Provider { status: 200, message: e.to_string() });
    }
    Ok(body["data"].clone())
}

pub async fn run(ctx: &Ctx, action: &str, input: &Value) -> Result<Value, Error> {
    match action {
        "search_issues" => {
            let d = gql(
                ctx,
                "query($q: String!) { searchIssues(term: $q, first: 20) { nodes { identifier title url state { name } assignee { name } } } }",
                json!({ "q": text(input, "query")? }),
            )
            .await?;
            Ok(json!(d
                .pointer("/searchIssues/nodes")
                .and_then(Value::as_array)
                .cloned()
                .unwrap_or_default()
                .iter()
                .map(|i| json!({ "issue": i["identifier"], "title": i["title"], "state": i.pointer("/state/name"), "assignee": i.pointer("/assignee/name"), "url": i["url"] }))
                .collect::<Vec<_>>()))
        }
        "read_issue" => {
            let d = gql(
                ctx,
                "query($id: String!) { issue(id: $id) { identifier title description url state { name } comments(first: 50) { nodes { body createdAt user { name } } } } }",
                json!({ "id": text(input, "issue")? }),
            )
            .await?;
            let i = &d["issue"];
            Ok(json!({
                "issue": i["identifier"], "title": i["title"], "description": i["description"], "state": i.pointer("/state/name"), "url": i["url"],
                "comments": i.pointer("/comments/nodes").and_then(Value::as_array).cloned().unwrap_or_default().iter().map(|c| json!({ "author": c.pointer("/user/name"), "body": c["body"], "at": c["createdAt"] })).collect::<Vec<_>>(),
            }))
        }
        "comment_on_issue" => {
            // The issue's own id, from its identifier (ENG-123) or id, then the comment on it.
            let d = gql(ctx, "query($id: String!) { issue(id: $id) { id } }", json!({ "id": text(input, "issue")? })).await?;
            let id = d.pointer("/issue/id").and_then(Value::as_str).ok_or_else(|| Error::Input("no such issue".into()))?;
            let d = gql(
                ctx,
                "mutation($id: String!, $b: String!) { commentCreate(input: { issueId: $id, body: $b }) { success comment { id url } } }",
                json!({ "id": id, "b": text(input, "body")? }),
            )
            .await?;
            Ok(json!({ "posted": d.pointer("/commentCreate/success"), "url": d.pointer("/commentCreate/comment/url") }))
        }
        other => Err(unknown("linear", other)),
    }
}
