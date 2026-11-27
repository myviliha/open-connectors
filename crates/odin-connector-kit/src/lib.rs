//! Build ODIN connectors. A connector is an MCP server plus a manifest: what it reads, its actions (every one that sends or changes
//! something asks the person first), its events, and how it signs in with every scope and why. This kit gives the manifest and its
//! rules (the same ODIN's review applies) and the webhook signature checks providers use. Documentation:
//! <https://viliha.com/connectors>.
pub mod manifest;
pub mod webhook;
