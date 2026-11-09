// SPDX-License-Identifier: AGPL-3.0-or-later
//! Integration tests for OpenCode-compatible configuration loading.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use smutje_config::{
    AgentMode, ConfigLoader, PermissionAction, PermissionRule, builtin_agents, expand_command,
};
use tempfile::TempDir;

fn write(path: &Path, content: &str) {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).unwrap();
    }
    fs::write(path, content).unwrap();
}

fn loader(cwd: &Path, home: &Path) -> ConfigLoader {
    ConfigLoader::new(cwd)
        .with_home(home.to_path_buf())
        .with_env(BTreeMap::new())
}

#[test]
fn jsonc_with_comments_and_trailing_commas() {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    let cwd = tmp.path().join("project");
    fs::create_dir_all(&cwd).unwrap();

    write(
        &home.join(".config/opencode/opencode.jsonc"),
        r#"{
            // line comment
            "model": "anthropic/claude",
            /* block comment */
            "provider": {
                "custom": {
                    "options": { "api_key": "secret", },
                },
            },
        }"#,
    );

    let loaded = loader(&cwd, &home).load().unwrap();
    assert_eq!(loaded.config.model.as_deref(), Some("anthropic/claude"));
    assert_eq!(
        loaded.config.provider["custom"].options.api_key.as_deref(),
        Some("secret")
    );
}

#[test]
fn global_and_project_merge_deeply() {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    let project = tmp.path().join("project");
    fs::create_dir_all(&project).unwrap();

    write(
        &home.join(".config/opencode/opencode.json"),
        r#"{
            "model": "global/model",
            "provider": {
                "anthropic": {
                    "name": "Anthropic",
                    "options": {
                        "api_key": "global-key",
                        "headers": { "x-global": "1" }
                    },
                    "models": { "m1": { "name": "M1" } }
                }
            },
            "agent": {
                "build": { "model": "global/agent" }
            }
        }"#,
    );
    write(
        &project.join("opencode.json"),
        r#"{
            "model": "project/model",
            "provider": {
                "anthropic": {
                    "options": {
                        "base_url": "https://example.test",
                        "headers": { "x-project": "2" }
                    },
                    "models": { "m2": { "name": "M2" } }
                }
            },
            "agent": {
                "build": { "temperature": 0.2 }
            }
        }"#,
    );

    let loaded = loader(&project, &home).load().unwrap();
    assert_eq!(loaded.config.model.as_deref(), Some("project/model"));

    let provider = &loaded.config.provider["anthropic"];
    assert_eq!(provider.name.as_deref(), Some("Anthropic"));
    assert_eq!(provider.options.api_key.as_deref(), Some("global-key"));
    assert_eq!(
        provider.options.base_url.as_deref(),
        Some("https://example.test")
    );
    assert_eq!(provider.options.headers.get("x-global").unwrap(), "1");
    assert_eq!(provider.options.headers.get("x-project").unwrap(), "2");
    assert_eq!(provider.models.len(), 2);
    assert!(provider.models.contains_key("m1"));
    assert!(provider.models.contains_key("m2"));

    let build = &loaded.config.agent["build"];
    assert_eq!(build.model.as_deref(), Some("global/agent"));
    assert!((build.temperature.unwrap() - 0.2).abs() < f32::EPSILON);
}

#[test]
fn env_and_file_substitution() {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    let cwd = tmp.path().join("project");
    fs::create_dir_all(&cwd).unwrap();

    write(&home.join(".config/opencode/secret.txt"), "from-file\n");
    write(
        &home.join(".config/opencode/opencode.json"),
        r#"{
            "model": "{env:MODEL_ID}",
            "small_model": "{env:UNSET_VARIABLE}",
            "provider": {
                "custom": {
                    "options": { "api_key": "{file:secret.txt}" }
                }
            }
        }"#,
    );

    let mut env = BTreeMap::new();
    env.insert("MODEL_ID".to_owned(), "custom/model".to_owned());

    let loaded = ConfigLoader::new(&cwd)
        .with_home(home)
        .with_env(env)
        .load()
        .unwrap();

    assert_eq!(loaded.config.model.as_deref(), Some("custom/model"));
    assert_eq!(loaded.config.small_model.as_deref(), Some(""));
    assert_eq!(
        loaded.config.provider["custom"].options.api_key.as_deref(),
        Some("from-file")
    );
}

#[test]
fn markdown_agent_with_and_without_frontmatter() {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    let cwd = tmp.path().join("project");
    fs::create_dir_all(&cwd).unwrap();

    write(
        &home.join(".config/opencode/agent/reviewer.md"),
        r#"---
description: Reviews code
mode: subagent
model: anthropic/claude
temperature: 0.3
tools:
  write: false
  bash: true
permission:
  edit: deny
  bash:
    "git *": allow
---
You review code carefully.
"#,
    );
    write(
        &home.join(".config/opencode/agent/plain.md"),
        "Plain body prompt.\n",
    );

    let loaded = loader(&cwd, &home).load().unwrap();

    let reviewer = &loaded.agents["reviewer"];
    assert_eq!(reviewer.mode, AgentMode::Subagent);
    assert_eq!(reviewer.model.as_deref(), Some("anthropic/claude"));
    assert!((reviewer.temperature.unwrap() - 0.3).abs() < f32::EPSILON);
    assert_eq!(reviewer.description.as_deref(), Some("Reviews code"));
    assert_eq!(reviewer.prompt, "You review code carefully.");
    let tools = reviewer.tools.as_ref().unwrap();
    assert_eq!(tools.get("write"), Some(&false));
    assert_eq!(tools.get("bash"), Some(&true));

    let permission = reviewer.permission.as_ref().unwrap();
    assert_eq!(
        permission.get("edit"),
        Some(&PermissionRule::Action(PermissionAction::Deny))
    );
    match permission.get("bash") {
        Some(PermissionRule::Patterns(patterns)) => {
            assert_eq!(patterns.get("git *"), Some(&PermissionAction::Allow));
        }
        other => panic!("expected pattern rule, got {other:?}"),
    }

    let plain = &loaded.agents["plain"];
    assert_eq!(plain.mode, AgentMode::Primary);
    assert_eq!(plain.prompt, "Plain body prompt.");
}

#[test]
fn markdown_command_and_expand_command() {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    let cwd = tmp.path().join("project");
    fs::create_dir_all(&cwd).unwrap();

    write(
        &home.join(".config/opencode/command/review.md"),
        r#"---
description: Review a change
agent: plan
model: anthropic/claude
subtask: true
---
Review $ARGUMENTS now.
"#,
    );

    let loaded = loader(&cwd, &home).load().unwrap();
    let command = &loaded.commands["review"];
    assert_eq!(command.description.as_deref(), Some("Review a change"));
    assert_eq!(command.agent.as_deref(), Some("plan"));
    assert_eq!(command.model.as_deref(), Some("anthropic/claude"));
    assert!(command.subtask);
    assert_eq!(
        expand_command(&command.template, "src/main.rs"),
        "Review src/main.rs now."
    );
}

#[test]
fn explicit_instruction_globs_are_sorted_and_deduped() {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    let project = tmp.path().join("project");
    fs::create_dir_all(&project).unwrap();

    write(
        &project.join("opencode.json"),
        r#"{ "instructions": ["docs/*.md", "docs/**/*.md"] }"#,
    );
    write(&project.join("docs/b.md"), "B");
    write(&project.join("docs/a.md"), "A");
    write(&project.join("docs/nested/c.md"), "C");

    let loaded = loader(&project, &home).load().unwrap();
    let contents: Vec<&str> = loaded
        .instructions
        .iter()
        .map(|file| file.content.as_str())
        .collect();
    assert_eq!(contents, vec!["A", "B", "C"]);
}

#[test]
fn default_agents_md_is_loaded_and_claude_md_is_not() {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    let project = tmp.path().join("project");
    fs::create_dir_all(&project).unwrap();

    write(&project.join("AGENTS.md"), "project rules");
    write(&project.join("CLAUDE.md"), "other rules");

    let loaded = loader(&project, &home).load().unwrap();
    assert_eq!(loaded.instructions.len(), 1);
    assert_eq!(loaded.instructions[0].content, "project rules");
    assert!(loaded.instructions[0].path.ends_with("AGENTS.md"));
}

#[test]
fn builtin_agents_are_present_and_plan_is_read_only() {
    let agents = builtin_agents();
    assert!(agents.contains_key("build"));
    assert!(agents.contains_key("plan"));

    let plan = &agents["plan"];
    let tools = plan.tools.as_ref().unwrap();
    for tool in ["write", "edit", "multiedit", "patch"] {
        assert_eq!(tools.get(tool), Some(&false), "{tool} should be disabled");
    }

    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    let project = tmp.path().join("project");
    fs::create_dir_all(&project).unwrap();
    let loaded = loader(&project, &home).load().unwrap();
    assert!(loaded.agents.contains_key("build"));
    assert!(loaded.agents.contains_key("plan"));
    assert_eq!(loaded.default_agent(), "build");
}

#[test]
fn project_config_is_discovered_from_a_nested_cwd() {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    let project = tmp.path().join("project");
    let nested = project.join("nested");
    let deep = nested.join("deep/work");
    fs::create_dir_all(&deep).unwrap();

    write(
        &project.join("opencode.json"),
        r#"{ "model": "root/model" }"#,
    );
    write(
        &nested.join("opencode.json"),
        r#"{ "model": "nested/model" }"#,
    );

    let loaded = loader(&deep, &home).load().unwrap();
    assert_eq!(loaded.config.model.as_deref(), Some("nested/model"));
    assert!(
        loaded
            .sources
            .iter()
            .any(|path| path == &nested.join("opencode.json"))
    );
}

#[test]
fn empty_config_is_valid_and_malformed_config_names_the_path() {
    let tmp = TempDir::new().unwrap();
    let home = tmp.path().join("home");
    let project = tmp.path().join("project");
    fs::create_dir_all(&project).unwrap();

    write(&project.join("opencode.json"), "");
    assert!(loader(&project, &home).load().is_ok());

    write(&project.join("opencode.json"), "{ this is not json");
    let error = loader(&project, &home).load().unwrap_err();
    let message = error.to_string();
    assert!(message.contains("opencode.json"), "{message}");
}
