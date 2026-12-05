//! ODIN Open Connectors as an MCP server over stdio: one connector's actions as tools, for any MCP client.
//!
//! ```text
//! ODIN_CONNECTOR_TOKEN=... odin-connectors-mcp slack
//! ```
//!
//! - The tools are the connector's manifest actions, with their JSON Schema; reading tools are marked read-only.
//! - The person's credential comes from `ODIN_CONNECTOR_TOKEN`, and connector settings from `ODIN_CONNECTOR_SETTING_<NAME>`
//!   (such as `ODIN_CONNECTOR_SETTING_PHONE_NUMBER_ID`). Nothing is stored.
//! - Every tool that sends or changes something asks the person first: the server asks the client to confirm (MCP elicitation)
//!   and runs only on a yes. A host that approves actions itself (ODIN's gate) sets `ODIN_CONNECTORS_HOST_APPROVES=1`. When
//!   neither is possible the action is refused, never run silently.
use odin_connectors::{run, Ctx, IMPLEMENTED};
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock as Content, Implementation, ListToolsResult, PaginatedRequestParams,
    ServerCapabilities, ServerConfig, Tool, ToolAnnotations,
};
use rmcp::service::{ElicitationError, RequestContext, RoleServer};
use rmcp::{ErrorData as McpError, ServerHandler, ServiceExt};
use serde_json::{Map, Value};
use std::sync::Arc;

/// Every connector's manifest, built into the binary so it always matches the code.
const MANIFESTS: &[(&str, &str)] = &[
    ("slack", include_str!("../../../connectors/slack/manifest.json")),
    ("teams", include_str!("../../../connectors/teams/manifest.json")),
    ("gmail", include_str!("../../../connectors/gmail/manifest.json")),
    ("google-chat", include_str!("../../../connectors/google-chat/manifest.json")),
    ("whatsapp-business", include_str!("../../../connectors/whatsapp-business/manifest.json")),
    ("github", include_str!("../../../connectors/github/manifest.json")),
    ("gitlab", include_str!("../../../connectors/gitlab/manifest.json")),
    ("linear", include_str!("../../../connectors/linear/manifest.json")),
    ("notion", include_str!("../../../connectors/notion/manifest.json")),
    ("discord", include_str!("../../../connectors/discord/manifest.json")),
    ("telegram", include_str!("../../../connectors/telegram/manifest.json")),
    ("x", include_str!("../../../connectors/x/manifest.json")),
    ("messenger", include_str!("../../../connectors/messenger/manifest.json")),
    ("instagram", include_str!("../../../connectors/instagram/manifest.json")),
    ("twilio", include_str!("../../../connectors/twilio/manifest.json")),
    ("twitch", include_str!("../../../connectors/twitch/manifest.json")),
];

/// The person's answer to "may I do this?".
#[derive(Debug, serde::Deserialize, schemars::JsonSchema)]
struct Confirm {
    #[schemars(description = "Yes to run it, no to stop")]
    approve: bool,
}
rmcp::elicit_safe!(Confirm);

/// What happened when the person was asked.
#[derive(Debug, PartialEq)]
enum Approval {
    Approved,
    Declined,
    /// The client cannot ask the person (no elicitation, or a protocol that forbids it).
    CannotAsk,
}

struct Server {
    id: String,
    manifest: Value,
    ctx: Ctx,
    host_approves: bool,
}

impl Server {
    fn new(id: &str, token: String, settings: Vec<(String, String)>, host_approves: bool) -> Result<Self, String> {
        let (_, raw) = MANIFESTS.iter().find(|(m, _)| *m == id).ok_or_else(|| format!("no connector {id}; one of: {}", names()))?;
        let manifest: Value = serde_json::from_str(raw).map_err(|e| e.to_string())?;
        let mut ctx = Ctx::new(token);
        for (k, v) in settings {
            ctx = ctx.with_setting(&k, v);
        }
        Ok(Self { id: id.into(), manifest, ctx, host_approves })
    }

    fn action(&self, name: &str) -> Option<&Value> {
        self.manifest["actions"].as_array()?.iter().find(|a| a["name"] == name)
    }

    /// The connector's manifest actions as MCP tools.
    fn tools(&self) -> Vec<Tool> {
        self.manifest["actions"]
            .as_array()
            .map(|actions| {
                actions
                    .iter()
                    .map(|a| {
                        let writes = a["writes"].as_bool().unwrap_or(true);
                        let schema: Map<String, Value> = a["input"].as_object().cloned().unwrap_or_default();
                        let description = format!("{}{}", a["description"].as_str().unwrap_or(""), if writes { " (asks the person first)" } else { "" });
                        let mut t = Tool::new(a["name"].as_str().unwrap_or("").to_string(), description, Arc::new(schema));
                        t.annotations = Some(ToolAnnotations::new().read_only(!writes).destructive(writes));
                        t
                    })
                    .collect()
            })
            .unwrap_or_default()
    }

    /// Run a tool, after `approval` for one that writes.
    async fn execute(&self, name: &str, input: Value, approval: impl std::future::Future<Output = Approval>) -> CallToolResult {
        let Some(action) = self.action(name) else {
            return CallToolResult::error(vec![Content::text(format!("{} has no tool {name}", self.id))]);
        };
        if action["writes"].as_bool().unwrap_or(true) && !self.host_approves {
            match approval.await {
                Approval::Approved => {}
                Approval::Declined => return CallToolResult::error(vec![Content::text("The person declined, so nothing was sent or changed.")]),
                Approval::CannotAsk => {
                    return CallToolResult::error(vec![Content::text(
                        "This action sends or changes something, and this client cannot ask the person to confirm it, so it was not run. Use a client that supports confirmation, or a host that approves actions (ODIN_CONNECTORS_HOST_APPROVES=1).",
                    )]);
                }
            }
        }
        match run(&self.ctx, &self.id, name, &input).await {
            Ok(v) => CallToolResult::success(vec![Content::text(v.to_string())]),
            Err(e) => CallToolResult::error(vec![Content::text(e.to_string())]),
        }
    }
}

/// Ask the person through the client, in words they can judge.
async fn ask(context: &RequestContext<RoleServer>, connector: &str, name: &str, input: &Value) -> Approval {
    let message = format!("{connector} wants to run {name} with {input}. Allow it?");
    match context.peer.elicit::<Confirm>(message).await {
        Ok(Some(Confirm { approve: true })) => Approval::Approved,
        Ok(_) | Err(ElicitationError::UserDeclined) | Err(ElicitationError::UserCancelled) => Approval::Declined,
        Err(_) => Approval::CannotAsk,
    }
}

impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new(format!("odin-connector-{}", self.id), env!("CARGO_PKG_VERSION")))
            .with_instructions(format!(
                "{}: {} Tools that send or change something ask the person first.",
                self.manifest["name"].as_str().unwrap_or(&self.id),
                self.manifest["description"].as_str().unwrap_or("")
            ))
    }

    async fn list_tools(&self, _request: Option<PaginatedRequestParams>, _context: RequestContext<RoleServer>) -> Result<ListToolsResult, McpError> {
        Ok(ListToolsResult { tools: self.tools(), ..Default::default() })
    }

    async fn call_tool(&self, request: CallToolRequestParams, context: RequestContext<RoleServer>) -> Result<CallToolResponse, McpError> {
        let input = Value::Object(request.arguments.clone().unwrap_or_default());
        let name = request.name.to_string();
        let result = self.execute(&name, input.clone(), ask(&context, &self.id, &name, &input)).await;
        Ok(result.into())
    }
}

fn names() -> String {
    IMPLEMENTED.iter().map(|(id, _)| *id).collect::<Vec<_>>().join(", ")
}

fn settings_from_env() -> Vec<(String, String)> {
    std::env::vars().filter_map(|(k, v)| k.strip_prefix("ODIN_CONNECTOR_SETTING_").map(|s| (s.to_ascii_lowercase(), v))).collect()
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // The connector's name, looked up in names(); args[0] is never read, so Semgrep's argv[0] rule does not apply.
    // nosemgrep: rust.lang.security.args.args
    let id = std::env::args().nth(1).ok_or_else(|| format!("usage: odin-connectors-mcp <connector>; one of: {}", names()))?;
    let token = std::env::var("ODIN_CONNECTOR_TOKEN").map_err(|_| "set ODIN_CONNECTOR_TOKEN to the person's credential for this connector")?;
    let host_approves = std::env::var("ODIN_CONNECTORS_HOST_APPROVES").is_ok_and(|v| v == "1");
    let server = Server::new(&id, token, settings_from_env(), host_approves)?;
    server.serve(rmcp::transport::stdio()).await?.waiting().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn server(id: &str, host_approves: bool) -> Server {
        Server::new(id, "person-test-token".into(), vec![], host_approves).unwrap()
    }

    #[test]
    fn every_implemented_connector_has_its_manifest_built_in() {
        for (id, actions) in IMPLEMENTED {
            let s = server(id, false);
            let tools: Vec<String> = s.tools().iter().map(|t| t.name.to_string()).collect();
            assert_eq!(tools.len(), actions.len(), "{id}");
        }
        assert!(Server::new("myspace", "t".into(), vec![], false).is_err());
    }

    #[test]
    fn reading_tools_are_read_only_and_writing_tools_say_they_ask_first() {
        let s = server("slack", false);
        let tools = s.tools();
        let search = tools.iter().find(|t| t.name == "search_messages").unwrap();
        let post = tools.iter().find(|t| t.name == "post_message").unwrap();
        assert_eq!(search.annotations.as_ref().unwrap().read_only_hint, Some(true));
        assert_eq!(post.annotations.as_ref().unwrap().destructive_hint, Some(true));
        assert!(post.description.as_deref().unwrap().contains("asks the person first"));
        assert_eq!(post.input_schema["required"], json!(["channel", "body"]));
    }

    fn text_of(r: &CallToolResult) -> String {
        serde_json::to_string(&r.content).unwrap()
    }

    #[tokio::test]
    async fn a_writing_tool_never_runs_without_a_yes() {
        let s = server("slack", false);
        let input = json!({ "channel": "C1", "body": "hi" });
        let declined = s.execute("post_message", input.clone(), async { Approval::Declined }).await;
        assert_eq!(declined.is_error, Some(true));
        assert!(text_of(&declined).contains("declined"));
        let cannot = s.execute("post_message", input, async { Approval::CannotAsk }).await;
        assert_eq!(cannot.is_error, Some(true));
        assert!(text_of(&cannot).contains("cannot ask the person"));
    }

    #[tokio::test]
    async fn a_reading_tool_runs_without_asking_and_unknown_tools_are_refused() {
        // Unreachable provider (port 9 refuses): the call is made, so the error is the provider's, not an approval refusal.
        let mut s = server("slack", false);
        s.ctx = Ctx::new("t").with_base("http://127.0.0.1:9");
        let r = s.execute("search_messages", json!({ "query": "x" }), async { panic!("a read never asks") }).await;
        assert!(text_of(&r).contains("did not answer"), "{}", text_of(&r));
        let unknown = s.execute("delete_workspace", json!({}), async { Approval::Approved }).await;
        assert_eq!(unknown.is_error, Some(true));
    }

    #[tokio::test]
    async fn a_host_that_approves_skips_the_question() {
        let mut s = server("slack", true);
        s.ctx = Ctx::new("t").with_base("http://127.0.0.1:9");
        let r = s.execute("post_message", json!({ "channel": "C1", "body": "hi" }), async { panic!("the host approved already") }).await;
        assert!(text_of(&r).contains("did not answer"));
    }
}
