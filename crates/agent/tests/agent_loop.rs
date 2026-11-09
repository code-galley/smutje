// SPDX-License-Identifier: AGPL-3.0-or-later
//! Integration test: a scripted model reads and edits a real file through the
//! tool layer, asks for permission, and finishes the turn.

use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicI64, AtomicUsize, Ordering},
    },
};

use async_trait::async_trait;
use chrono::Utc;
use smutje_agent::{
    AgentLoop, AgentRuntime, AgentStore, LoopSettings, NewAgentMessage, PermissionBroker,
    PermissionEngine, PermissionRequest,
};
use smutje_config::{
    ConfigLoader, LoadedConfig, PermissionAction, PermissionConfig, PermissionRule,
};
use smutje_protocol::{
    Author, Event, EventId, EventPayload, Message, MessageId, MessageRole, ModelInfo, Part, PartId,
    PermissionDecision, ProjectId, Session, SessionId, SessionStatus,
};
use smutje_providers::{FinishReason, MockProvider, ProviderRegistry, StreamEvent, ToolCall};
use smutje_sandbox::LocalSandbox;
use smutje_tools::{MemoryTodoStore, ToolRegistry};
use tokio::sync::Mutex as AsyncMutex;
use uuid::Uuid;

struct RecordingBroker {
    calls: AtomicUsize,
    answer: PermissionDecision,
}

impl RecordingBroker {
    fn new(answer: PermissionDecision) -> Self {
        Self {
            calls: AtomicUsize::new(0),
            answer,
        }
    }
}

#[async_trait]
impl PermissionBroker for RecordingBroker {
    async fn ask(&self, request: PermissionRequest) -> PermissionDecision {
        assert_eq!(request.tool, "write");
        assert!(!request.description.is_empty());
        self.calls.fetch_add(1, Ordering::SeqCst);
        self.answer
    }
}

struct MemoryStore {
    session: Session,
    messages: AsyncMutex<Vec<Message>>,
    events: AsyncMutex<Vec<Event>>,
    next_event: AtomicI64,
}

impl MemoryStore {
    fn new(session: Session) -> Self {
        Self {
            session,
            messages: AsyncMutex::new(Vec::new()),
            events: AsyncMutex::new(Vec::new()),
            next_event: AtomicI64::new(1),
        }
    }

    async fn seed_user_message(&self, text: &str) {
        self.messages.lock().await.push(Message {
            id: MessageId::from_uuid(Uuid::new_v4()),
            session_id: self.session.id,
            role: MessageRole::User,
            parts: vec![Part::Text {
                id: PartId::from_uuid(Uuid::new_v4()),
                text: text.to_string(),
            }],
            author: Some(Author {
                user_id: None,
                device_id: None,
                display_name: Some("tester".into()),
            }),
            created_at: Utc::now(),
        });
    }

    fn event(&self, payload: EventPayload) -> Event {
        Event {
            id: EventId::new(self.next_event.fetch_add(1, Ordering::SeqCst)),
            session_id: self.session.id,
            created_at: Utc::now(),
            payload,
        }
    }
}

#[async_trait]
impl AgentStore for MemoryStore {
    async fn load_messages(&self, _session_id: SessionId) -> smutje_agent::Result<Vec<Message>> {
        Ok(self.messages.lock().await.clone())
    }

    async fn append_message(
        &self,
        session_id: SessionId,
        message: NewAgentMessage,
    ) -> smutje_agent::Result<(Message, Event)> {
        let stored = Message {
            id: MessageId::from_uuid(Uuid::new_v4()),
            session_id,
            role: message.role,
            parts: message.parts,
            author: message.author,
            created_at: Utc::now(),
        };
        self.messages.lock().await.push(stored.clone());
        let event = self.event(EventPayload::MessageCreated {
            message: stored.clone(),
        });
        self.events.lock().await.push(event.clone());
        Ok((stored, event))
    }

    async fn update_message(
        &self,
        id: MessageId,
        parts: Vec<Part>,
    ) -> smutje_agent::Result<Message> {
        let mut messages = self.messages.lock().await;
        let message = messages
            .iter_mut()
            .find(|message| message.id == id)
            .ok_or_else(|| smutje_agent::AgentError::Store("message missing".into()))?;
        message.parts = parts;
        Ok(message.clone())
    }

    async fn append_event(
        &self,
        _session_id: SessionId,
        payload: EventPayload,
    ) -> smutje_agent::Result<Event> {
        let event = self.event(payload);
        self.events.lock().await.push(event.clone());
        Ok(event)
    }

    async fn set_session_status(
        &self,
        _session_id: SessionId,
        status: SessionStatus,
    ) -> smutje_agent::Result<Session> {
        let mut session = self.session.clone();
        session.status = status;
        Ok(session)
    }
}

fn mock_provider() -> MockProvider {
    let model = ModelInfo {
        provider: "mock".into(),
        id: "mock-model".into(),
        name: "Mock".into(),
        context_window: 32_000,
        max_output_tokens: 4_096,
        supports_tools: true,
        supports_reasoning: false,
        cost: None,
    };
    MockProvider::new(
        "mock",
        vec![model],
        vec![
            vec![
                StreamEvent::TextDelta("Reading the file.\n".into()),
                StreamEvent::ToolCall(ToolCall {
                    id: "call-read".into(),
                    name: "read".into(),
                    input: serde_json::json!({ "path": "hello.txt" }),
                }),
                StreamEvent::Finish(FinishReason::ToolCalls),
            ],
            vec![
                StreamEvent::TextDelta("Updating the file.\n".into()),
                StreamEvent::ToolCall(ToolCall {
                    id: "call-write".into(),
                    name: "write".into(),
                    input: serde_json::json!({
                        "path": "hello.txt",
                        "content": "hello from the agent\n"
                    }),
                }),
                StreamEvent::Usage(smutje_protocol::TokenUsage {
                    input_tokens: 42,
                    output_tokens: 7,
                    cost_usd: None,
                }),
                StreamEvent::Finish(FinishReason::ToolCalls),
            ],
            vec![
                StreamEvent::TextDelta("done".into()),
                StreamEvent::Finish(FinishReason::Stop),
            ],
        ],
    )
}

fn permissions() -> PermissionConfig {
    let mut rules = PermissionConfig::default();
    rules.insert(
        "read".into(),
        PermissionRule::Action(PermissionAction::Allow),
    );
    rules.insert(
        "write".into(),
        PermissionRule::Action(PermissionAction::Ask),
    );
    rules
}

fn config_for(root: &Path) -> LoadedConfig {
    std::fs::write(root.join("AGENTS.md"), "Use clear commit messages.").unwrap();
    ConfigLoader::new(root).load().unwrap()
}

#[tokio::test]
async fn agent_reads_edits_and_asks_for_permission() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    std::fs::write(root.join("hello.txt"), "hello\n").unwrap();

    let session = Session {
        id: SessionId::from_uuid(Uuid::new_v4()),
        project_id: ProjectId::from_uuid(Uuid::new_v4()),
        title: "agent test".into(),
        status: SessionStatus::Idle,
        executor_device_id: None,
        agent: Some("build".into()),
        model: Some("mock/mock-model".into()),
        created_at: Utc::now(),
        updated_at: Utc::now(),
    };
    let store = Arc::new(MemoryStore::new(session.clone()));
    store.seed_user_message("Please update hello.txt.").await;

    let broker = Arc::new(RecordingBroker::new(PermissionDecision::AllowOnce));
    let mut registry = ProviderRegistry::new();
    registry.register(Arc::new(mock_provider()));

    let runtime = AgentRuntime {
        providers: Arc::new(registry),
        tools: Arc::new(ToolRegistry::builtin()),
        permissions: Arc::new(PermissionEngine::new(permissions(), broker.clone())),
        store: store.clone(),
        sandbox: Arc::new(LocalSandbox::new(root)),
        config: Arc::new(config_for(root)),
        todos: Arc::new(MemoryTodoStore::default()),
        settings: LoopSettings {
            default_model: Some("mock/mock-model".into()),
            ..LoopSettings::default()
        },
        diagnostics: None,
    };

    let result = AgentLoop::new(runtime, session, "test-project", root)
        .run()
        .await
        .unwrap();

    assert_eq!(result.text, "done");
    assert_eq!(result.steps, 3);
    assert_eq!(result.usage.input_tokens, 42);
    assert_eq!(broker.calls.load(Ordering::SeqCst), 1);
    assert_eq!(
        std::fs::read_to_string(root.join("hello.txt")).unwrap(),
        "hello from the agent\n"
    );

    let messages = store.messages.lock().await;
    let roles: Vec<_> = messages.iter().map(|message| message.role).collect();
    assert_eq!(
        roles,
        vec![
            MessageRole::User,
            MessageRole::Assistant,
            MessageRole::Tool,
            MessageRole::Assistant,
            MessageRole::Tool,
            MessageRole::Assistant,
        ]
    );
    assert!(messages.iter().any(|message| message.parts.iter().any(
        |part| matches!(part, Part::ToolResult { tool, is_error: false, .. } if tool == "write")
    )));

    let events = store.events.lock().await;
    assert!(
        events
            .iter()
            .any(|event| matches!(event.payload, EventPayload::Usage { .. }))
    );
    assert!(
        events
            .iter()
            .any(|event| matches!(event.payload, EventPayload::PartDelta { .. }))
    );
    assert!(events.iter().any(|event| matches!(
        &event.payload,
        EventPayload::FileDiff { path, additions, .. } if path == "hello.txt" && *additions > 0
    )));
}

#[tokio::test]
async fn denying_permission_leaves_the_file_untouched() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    std::fs::write(root.join("hello.txt"), "hello\n").unwrap();

    let session = Session {
        id: SessionId::from_uuid(Uuid::new_v4()),
        project_id: ProjectId::from_uuid(Uuid::new_v4()),
        title: "agent test".into(),
        status: SessionStatus::Idle,
        executor_device_id: None,
        agent: Some("build".into()),
        model: Some("mock/mock-model".into()),
        created_at: Utc::now(),
        updated_at: Utc::now(),
    };
    let store = Arc::new(MemoryStore::new(session.clone()));
    store.seed_user_message("Please update hello.txt.").await;

    let broker = Arc::new(RecordingBroker::new(PermissionDecision::DenyOnce));
    let mut registry = ProviderRegistry::new();
    registry.register(Arc::new(mock_provider()));

    let runtime = AgentRuntime {
        providers: Arc::new(registry),
        tools: Arc::new(ToolRegistry::builtin()),
        permissions: Arc::new(PermissionEngine::new(permissions(), broker.clone())),
        store: store.clone(),
        sandbox: Arc::new(LocalSandbox::new(root)),
        config: Arc::new(config_for(root)),
        todos: Arc::new(MemoryTodoStore::default()),
        settings: LoopSettings {
            default_model: Some("mock/mock-model".into()),
            ..LoopSettings::default()
        },
        diagnostics: None,
    };

    let result = AgentLoop::new(runtime, session, "test-project", root)
        .run()
        .await
        .unwrap();
    assert_eq!(result.text, "done");
    assert_eq!(broker.calls.load(Ordering::SeqCst), 1);
    assert_eq!(
        std::fs::read_to_string(root.join("hello.txt")).unwrap(),
        "hello\n"
    );
    let messages = store.messages.lock().await;
    assert!(messages.iter().any(|message| message.parts.iter().any(
        |part| matches!(part, Part::ToolResult { tool, is_error: true, .. } if tool == "write")
    )));
}

#[tokio::test]
async fn compaction_triggers_for_a_small_context_window() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    std::fs::write(root.join("hello.txt"), "hello\n").unwrap();
    let session = Session {
        id: SessionId::from_uuid(Uuid::new_v4()),
        project_id: ProjectId::from_uuid(Uuid::new_v4()),
        title: "compact".into(),
        status: SessionStatus::Idle,
        executor_device_id: None,
        agent: Some("build".into()),
        model: Some("mock/mock-model".into()),
        created_at: Utc::now(),
        updated_at: Utc::now(),
    };
    let store = Arc::new(MemoryStore::new(session.clone()));
    store
        .seed_user_message(&format!("Please update hello.txt. {}", "x".repeat(2_000)))
        .await;
    store.seed_user_message("Still there?").await;

    let model = ModelInfo {
        provider: "mock".into(),
        id: "mock-model".into(),
        name: "Mock".into(),
        context_window: 1_200,
        max_output_tokens: 256,
        supports_tools: true,
        supports_reasoning: false,
        cost: None,
    };
    let provider = MockProvider::new(
        "mock",
        vec![model],
        vec![
            // First call: summarisation.
            vec![
                StreamEvent::TextDelta("The user wants hello.txt updated.".into()),
                StreamEvent::Finish(FinishReason::Stop),
            ],
            // Second call: answer using the summary.
            vec![
                StreamEvent::TextDelta("done".into()),
                StreamEvent::Finish(FinishReason::Stop),
            ],
        ],
    );
    let mut registry = ProviderRegistry::new();
    registry.register(Arc::new(provider));

    let runtime = AgentRuntime {
        providers: Arc::new(registry),
        tools: Arc::new(ToolRegistry::builtin()),
        permissions: Arc::new(PermissionEngine::new(
            PermissionConfig::default(),
            Arc::new(RecordingBroker::new(PermissionDecision::AllowOnce)),
        )),
        store: store.clone(),
        sandbox: Arc::new(LocalSandbox::new(root)),
        config: Arc::new(config_for(root)),
        todos: Arc::new(MemoryTodoStore::default()),
        settings: LoopSettings {
            default_model: Some("mock/mock-model".into()),
            compaction_threshold: 0.5,
            ..LoopSettings::default()
        },
        diagnostics: None,
    };
    let result = AgentLoop::new(runtime, session, "test-project", root)
        .run()
        .await
        .unwrap();
    assert_eq!(result.text, "done");
    let events = store.events.lock().await;
    assert!(
        events
            .iter()
            .any(|event| matches!(event.payload, EventPayload::SessionCompacted { .. }))
    );
}

struct FakeDiagnostics {
    calls: AtomicUsize,
}

#[async_trait]
impl smutje_tools::DiagnosticsProvider for FakeDiagnostics {
    async fn diagnostics_for(
        &self,
        path: &std::path::Path,
        _content: &str,
    ) -> Vec<smutje_tools::FileDiagnostic> {
        self.calls.fetch_add(1, Ordering::SeqCst);
        vec![smutje_tools::FileDiagnostic {
            path: path.to_path_buf(),
            line: 1,
            column: 1,
            severity: smutje_tools::DiagnosticSeverity::Error,
            message: "mismatched types".into(),
            source: Some("rust-analyzer".into()),
            code: Some("E0308".into()),
        }]
    }
}

#[tokio::test]
async fn edit_diagnostics_are_appended_to_the_tool_result() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    std::fs::write(root.join("hello.txt"), "hello\n").unwrap();

    let session = Session {
        id: SessionId::from_uuid(Uuid::new_v4()),
        project_id: ProjectId::from_uuid(Uuid::new_v4()),
        title: "diagnostics".into(),
        status: SessionStatus::Idle,
        executor_device_id: None,
        agent: Some("build".into()),
        model: Some("mock/mock-model".into()),
        created_at: Utc::now(),
        updated_at: Utc::now(),
    };
    let store = Arc::new(MemoryStore::new(session.clone()));
    store.seed_user_message("Please update hello.txt.").await;

    let broker = Arc::new(RecordingBroker::new(PermissionDecision::AllowOnce));
    let diagnostics = Arc::new(FakeDiagnostics {
        calls: AtomicUsize::new(0),
    });
    let mut registry = ProviderRegistry::new();
    registry.register(Arc::new(mock_provider()));

    let runtime = AgentRuntime {
        providers: Arc::new(registry),
        tools: Arc::new(ToolRegistry::builtin()),
        permissions: Arc::new(PermissionEngine::new(permissions(), broker)),
        store: store.clone(),
        sandbox: Arc::new(LocalSandbox::new(root)),
        config: Arc::new(config_for(root)),
        todos: Arc::new(MemoryTodoStore::default()),
        settings: LoopSettings {
            default_model: Some("mock/mock-model".into()),
            ..LoopSettings::default()
        },
        diagnostics: Some(diagnostics.clone()),
    };

    let result = AgentLoop::new(runtime, session, "test-project", root)
        .run()
        .await
        .unwrap();
    assert_eq!(result.text, "done");
    assert!(diagnostics.calls.load(Ordering::SeqCst) >= 1);

    let messages = store.messages.lock().await;
    let write_result = messages
        .iter()
        .flat_map(|message| &message.parts)
        .find_map(|part| match part {
            Part::ToolResult { tool, output, .. } if tool == "write" => Some(output),
            _ => None,
        })
        .expect("write tool result");
    assert!(write_result.contains("Language server diagnostics"));
    assert!(write_result.contains("mismatched types"));
}
