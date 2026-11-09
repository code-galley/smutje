// SPDX-License-Identifier: AGPL-3.0-or-later
//! End-to-end stdio round trip against the mock MCP server binary.

use std::{collections::BTreeMap, time::Duration};

use serde_json::json;
use smutje_mcp::{McpClient, McpServerConfig, McpTransportConfig};

fn config() -> McpServerConfig {
    McpServerConfig {
        name: "mock".to_owned(),
        enabled: true,
        transport: McpTransportConfig::Local {
            command: vec![env!("CARGO_BIN_EXE_smutje-mock-mcp").to_owned()],
            environment: BTreeMap::new(),
            cwd: None,
        },
        request_timeout: Duration::from_secs(10),
        startup_timeout: Duration::from_secs(10),
    }
}

#[tokio::test]
async fn stdio_round_trip() {
    let client = McpClient::connect(config()).await.expect("connect");

    let mut names: Vec<String> = client.tools().into_iter().map(|tool| tool.name).collect();
    names.sort();
    assert_eq!(names, vec!["add", "echo", "fail"]);

    let echo = client
        .call_tool("echo", json!({"text": "hello"}))
        .await
        .expect("echo");
    assert!(!echo.is_error);
    assert_eq!(echo.content, "echo: hello");

    let add = client
        .call_tool("add", json!({"a": 2, "b": 3}))
        .await
        .expect("add");
    assert!(!add.is_error);
    assert_eq!(add.content, "sum: 5");

    let fail = client
        .call_tool("fail", json!({"message": "boom"}))
        .await
        .expect("fail");
    assert!(fail.is_error);
    assert_eq!(fail.content, "boom");
}

#[tokio::test]
async fn connection_errors_do_not_abort_other_servers() {
    let bad = McpServerConfig {
        name: "bad".to_owned(),
        enabled: true,
        transport: McpTransportConfig::Local {
            command: vec!["/definitely/not/a/real/mcp-binary".to_owned()],
            environment: BTreeMap::new(),
            cwd: None,
        },
        request_timeout: Duration::from_secs(1),
        startup_timeout: Duration::from_secs(1),
    };

    let connections = smutje_mcp::connect_all(vec![bad, config()]).await;
    assert_eq!(connections.clients.len(), 1);
    assert_eq!(connections.clients[0].name(), "mock");
    assert_eq!(connections.errors.len(), 1);
    assert!(connections.errors[0].starts_with("bad:"));
}
