// SPDX-License-Identifier: AGPL-3.0-or-later
//! Live rust-analyzer diagnostics test.
//!
//! The test skips cleanly when `rust-analyzer` is not installed. It never uses
//! the network; the fixture project has no dependencies.

use std::time::Duration;

use smutje_lsp::{LspManager, LspServerConfig};
use smutje_tools::{DiagnosticSeverity, DiagnosticsProvider};

#[tokio::test(flavor = "multi_thread")]
async fn rust_analyzer_reports_a_type_error() {
    if !rust_analyzer_is_runnable() {
        eprintln!("skipping: rust-analyzer is not runnable");
        return;
    }

    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("src/lib.rs");
    let content = "pub fn f() -> i32 { \"no\" }\n";

    std::fs::create_dir_all(source.parent().unwrap()).unwrap();
    std::fs::write(
        directory.path().join("Cargo.toml"),
        "[package]\nname = \"lsp_fixture\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .unwrap();
    std::fs::write(&source, content).unwrap();

    let mut configs = LspServerConfig::defaults();
    for config in &mut configs {
        if config.id == "rust-analyzer" {
            config.diagnostics_timeout = Duration::from_secs(20);
        }
    }

    let manager = LspManager::new(directory.path(), configs);
    if !manager
        .available_servers()
        .iter()
        .any(|server| server == "rust-analyzer")
    {
        eprintln!("skipping: rust-analyzer is not on PATH");
        return;
    }

    let diagnostics = manager.diagnostics_for(&source, content).await;
    manager.shutdown().await;

    assert!(
        !diagnostics.is_empty(),
        "expected rust-analyzer diagnostics for a type error"
    );
    assert!(
        diagnostics.iter().any(|diagnostic| {
            diagnostic.severity == DiagnosticSeverity::Error
                || diagnostic.message.to_lowercase().contains("mismatch")
                || diagnostic.message.to_lowercase().contains("expected `i32`")
        }),
        "expected a type error, got: {diagnostics:?}"
    );
}

fn rust_analyzer_is_runnable() -> bool {
    let Ok(output) = std::process::Command::new("rust-analyzer")
        .arg("--version")
        .output()
    else {
        return false;
    };

    output.status.success()
}

#[tokio::test(flavor = "multi_thread")]
async fn rust_analyzer_completes_and_formats() {
    if !rust_analyzer_is_runnable() {
        eprintln!("skipping: rust-analyzer is not runnable");
        return;
    }

    let directory = tempfile::tempdir().unwrap();
    let source = directory.path().join("src/lib.rs");
    let content = "pub fn demo() {\n    let s = String::new(); s.\n}\n";
    let formatting_source = directory.path().join("src/fmt.rs");
    let formatting_content = "fn  main( ){ }\n";

    std::fs::create_dir_all(source.parent().unwrap()).unwrap();
    std::fs::write(
        directory.path().join("Cargo.toml"),
        "[package]\nname = \"lsp_completion_fixture\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n",
    )
    .unwrap();
    std::fs::write(&source, content).unwrap();
    std::fs::write(&formatting_source, formatting_content).unwrap();

    let mut configs = LspServerConfig::defaults();
    for config in &mut configs {
        if config.id == "rust-analyzer" {
            config.diagnostics_timeout = Duration::from_secs(20);
        }
    }

    let manager = LspManager::new(directory.path(), configs);
    if !manager
        .available_servers()
        .iter()
        .any(|server| server == "rust-analyzer")
    {
        eprintln!("skipping: rust-analyzer is not on PATH");
        return;
    }

    let line = content
        .lines()
        .position(|line| line.contains("s."))
        .expect("fixture line") as u32;
    let character = content
        .lines()
        .nth(line as usize)
        .and_then(|line| line.rfind('.'))
        .map(|dot| dot as u32 + 1)
        .expect("fixture dot");

    let completions = {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(30);
        loop {
            let completions = manager
                .completion(&source, content, line, character)
                .await
                .expect("completion request should succeed");
            if !completions.is_empty() || tokio::time::Instant::now() >= deadline {
                break completions;
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
    };
    eprintln!(
        "rust-analyzer returned {} completion items",
        completions.len()
    );
    assert!(
        !completions.is_empty(),
        "expected at least one completion item"
    );
    let expected = ["push_str", "len", "as_str"];
    assert!(
        completions
            .iter()
            .any(|item| expected.iter().any(|needle| item.label.contains(needle))),
        "expected a String method completion, got: {:?}",
        completions
            .iter()
            .map(|item| &item.label)
            .collect::<Vec<_>>()
    );

    let edits = manager
        .format(&formatting_source, formatting_content, 4, true)
        .await
        .expect("format request should succeed");
    eprintln!("rust-analyzer returned {} formatting edits", edits.len());
    let formatting_path = formatting_source.to_string_lossy().replace('\\', "/");
    for edit in &edits {
        assert_eq!(edit.path, formatting_path);
    }

    manager.shutdown().await;
}
