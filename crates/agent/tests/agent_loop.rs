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
use futures_util::StreamExt as _;
use smutje_agent::{
    AgentError, AgentLoop, AgentRuntime, AgentStore, Cancellation, LoopSettings, NewAgentMessage,
    PermissionBroker, PermissionEngine, PermissionRequest,
};
use smutje_config::{
    ConfigLoader, LoadedConfig, PermissionAction, PermissionConfig, PermissionRule,
};
use smutje_protocol::{
    Author, Event, EventId, EventPayload, Message, MessageId, MessageRole, ModelInfo, Part, PartId,
    PermissionDecision, ProjectId, Session, SessionId, SessionStatus,
};
use smutje_providers::{
    ChatRequest, FinishReason, MockProvider, Provider, ProviderError, ProviderRegistry,
    ProviderStream, StreamEvent, ToolCall,
};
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

/// A provider whose first event arrives and whose stream then never ends, so a
/// test can cancel while the loop is parked in `stream.next()`.
struct HangingProvider {
    model: ModelInfo,
    started: Arc<tokio::sync::Notify>,
}

#[async_trait]
impl Provider for HangingProvider {
    fn id(&self) -> &str {
        "mock"
    }

    async fn list_models(&self) -> Result<Vec<ModelInfo>, ProviderError> {
        Ok(vec![self.model.clone()])
    }

    fn stream(&self, _request: ChatRequest) -> ProviderStream {
        let started = self.started.clone();
        let first = async move {
            started.notify_one();
            Ok::<StreamEvent, ProviderError>(StreamEvent::TextDelta("partial".into()))
        };
        Box::pin(
            futures_util::stream::once(first).chain(futures_util::stream::pending::<
                Result<StreamEvent, ProviderError>,
            >()),
        )
    }
}

fn idle_session(model: &str) -> Session {
    Session {
        id: SessionId::from_uuid(Uuid::new_v4()),
        project_id: ProjectId::from_uuid(Uuid::new_v4()),
        title: "cancel test".into(),
        status: SessionStatus::Idle,
        executor_device_id: None,
        agent: Some("build".into()),
        model: Some(model.to_owned()),
        created_at: Utc::now(),
        updated_at: Utc::now(),
    }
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
    let provider = std::sync::Arc::new(MockProvider::new(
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
    ));
    let mut registry = ProviderRegistry::new();
    registry.register(provider.clone());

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
    // The summarisation call and the answering call must both ask the provider
    // for the resolved id. A `provider/model` string sent verbatim is a 404 on
    // every OpenAI-compatible endpoint, and it only surfaces once the context is
    // long enough to compact (2026-11-26).
    let requests = provider.requests();
    assert_eq!(requests.len(), 2, "summarise, then answer");
    assert_eq!(
        requests[0].model, "mock-model",
        "compaction must not send the provider/model reference"
    );
    assert_eq!(requests[1].model, "mock-model");
    let events = store.events.lock().await;
    assert!(
        events
            .iter()
            .any(|event| matches!(event.payload, EventPayload::SessionCompacted { .. }))
    );
}

/// A summary is the `small_model`'s job when the config names one.
///
/// The conversation's model may be a reasoning model that spends a small
/// output budget thinking; `small_model` is the documented escape hatch
/// ("for titles and summaries") and was parsed but never read.
#[tokio::test]
async fn summaries_run_on_the_small_model_when_it_resolves() {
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
        model: Some("main/main-model".into()),
        created_at: Utc::now(),
        updated_at: Utc::now(),
    };
    let store = Arc::new(MemoryStore::new(session.clone()));
    store
        .seed_user_message(&format!("Please update hello.txt. {}", "x".repeat(2_000)))
        .await;
    store.seed_user_message("Still there?").await;

    let model = |provider: &str, id: &str| ModelInfo {
        provider: provider.into(),
        id: id.into(),
        name: id.into(),
        context_window: 1_200,
        max_output_tokens: 8_192,
        supports_tools: true,
        supports_reasoning: false,
        cost: None,
    };
    let main = Arc::new(MockProvider::new(
        "main",
        vec![model("main", "main-model")],
        vec![vec![
            StreamEvent::TextDelta("done".into()),
            StreamEvent::Finish(FinishReason::Stop),
        ]],
    ));
    let small = Arc::new(MockProvider::new(
        "small",
        vec![model("small", "small-model")],
        vec![vec![
            StreamEvent::TextDelta("The user wants hello.txt updated.".into()),
            StreamEvent::Finish(FinishReason::Stop),
        ]],
    ));
    let mut registry = ProviderRegistry::new();
    registry.register(main.clone());
    registry.register(small.clone());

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
            default_model: Some("main/main-model".into()),
            small_model: Some("small/small-model".into()),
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

    let small_requests = small.requests();
    assert_eq!(
        small_requests.len(),
        1,
        "the summary is the small model's only call"
    );
    assert_eq!(small_requests[0].model, "small-model");
    assert_eq!(
        small_requests[0].max_output_tokens,
        Some(4_096),
        "the summary asks for room, capped by the model's maximum"
    );

    let main_requests = main.requests();
    assert_eq!(
        main_requests.len(),
        1,
        "the main model answered, it did not summarise"
    );
    assert_eq!(main_requests[0].model, "main-model");
}

/// An empty summary names what arrived and the knob that fixes it.
#[tokio::test]
async fn an_empty_summary_says_what_arrived_and_what_to_change() {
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

    let provider = Arc::new(MockProvider::new(
        "mock",
        vec![ModelInfo {
            provider: "mock".into(),
            id: "mock-model".into(),
            name: "Mock".into(),
            context_window: 1_200,
            max_output_tokens: 8_192,
            supports_tools: true,
            supports_reasoning: true,
            cost: None,
        }],
        // A reasoning model that spends the budget thinking: finish, no prose.
        vec![vec![StreamEvent::Finish(FinishReason::Stop)]],
    ));
    let mut registry = ProviderRegistry::new();
    registry.register(provider.clone());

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
    let error = match AgentLoop::new(runtime, session, "test-project", root)
        .run()
        .await
    {
        Ok(turn) => panic!("an empty summary must stop the turn, got {:?}", turn.text),
        Err(error) => error.to_string(),
    };
    assert!(error.contains("empty summary"), "{error}");
    assert!(
        error.contains("mock-model"),
        "the model must be named: {error}"
    );
    assert!(
        error.contains("small_model"),
        "the message must name the knob that fixes it: {error}"
    );
    assert!(error.contains("4096"), "the budget must be stated: {error}");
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

#[tokio::test]
async fn a_cancelled_turn_stops_before_the_first_model_call() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let session = idle_session("mock/mock-model");
    let store = Arc::new(MemoryStore::new(session.clone()));
    store.seed_user_message("do some work").await;

    let provider = Arc::new(mock_provider());
    let mut registry = ProviderRegistry::new();
    registry.register(provider.clone());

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
            ..LoopSettings::default()
        },
        diagnostics: None,
    };

    let cancellation = Arc::new(Cancellation::new());
    cancellation.cancel();
    let result = AgentLoop::new(runtime, session, "test-project", root)
        .with_cancellation(cancellation)
        .run()
        .await;

    assert!(
        matches!(result, Err(AgentError::Cancelled)),
        "a cancelled turn must return AgentError::Cancelled, got {result:?}"
    );
    assert!(
        provider.requests().is_empty(),
        "a turn cancelled at the step boundary must not call the model"
    );
}

#[tokio::test]
async fn cancelling_mid_stream_stops_and_keeps_the_partial_message() {
    let temp = tempfile::tempdir().unwrap();
    let root = temp.path();
    let session = idle_session("mock/hang");
    let store = Arc::new(MemoryStore::new(session.clone()));
    store.seed_user_message("say something long").await;

    let started = Arc::new(tokio::sync::Notify::new());
    let provider = Arc::new(HangingProvider {
        model: ModelInfo {
            provider: "mock".into(),
            id: "hang".into(),
            name: "Hanging".into(),
            context_window: 32_000,
            max_output_tokens: 4_096,
            supports_tools: true,
            supports_reasoning: false,
            cost: None,
        },
        started: started.clone(),
    });
    let mut registry = ProviderRegistry::new();
    registry.register(provider);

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
            default_model: Some("mock/hang".into()),
            ..LoopSettings::default()
        },
        diagnostics: None,
    };

    let cancellation = Arc::new(Cancellation::new());
    let signal = cancellation.clone();
    let agent =
        AgentLoop::new(runtime, session, "test-project", root).with_cancellation(cancellation);
    let handle = tokio::spawn(async move { agent.run().await });

    tokio::time::timeout(std::time::Duration::from_secs(5), started.notified())
        .await
        .expect("the model stream never started");

    // Wait until the first delta reached the store, so the cancel lands while
    // the loop is parked in `stream.next()` rather than before the event is
    // recorded.
    let mut saw_delta = false;
    for _ in 0..500 {
        if store.events.lock().await.iter().any(|event| {
            matches!(
                &event.payload,
                EventPayload::PartDelta { delta, .. } if delta == "partial"
            )
        }) {
            saw_delta = true;
            break;
        }
        tokio::task::yield_now().await;
    }
    assert!(saw_delta, "the first delta was never committed");

    signal.cancel();
    let result = tokio::time::timeout(std::time::Duration::from_secs(5), handle)
        .await
        .expect("a mid-stream cancel must stop the turn promptly")
        .expect("the turn task panicked");
    assert!(
        matches!(result, Err(AgentError::Cancelled)),
        "a mid-stream cancel must return AgentError::Cancelled, got {result:?}"
    );

    let messages = store.messages.lock().await;
    assert!(
        messages.iter().any(|message| {
            message.role == MessageRole::Assistant
                && message
                    .parts
                    .iter()
                    .any(|part| matches!(part, Part::Text { text, .. } if text == "partial"))
        }),
        "the partial assistant output must stay in the transcript: {messages:?}"
    );
}
