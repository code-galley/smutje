// SPDX-License-Identifier: AGPL-3.0-or-later
//! The streaming agent loop.

use std::{path::PathBuf, sync::Arc};

use futures_util::StreamExt;
use smutje_config::{AgentDefinition, InstructionFile, LoadedConfig};
use smutje_protocol::{
    EventPayload, Message, MessageId, MessageRole, Part, PartId, Session, SessionStatus, TokenUsage,
};
use smutje_providers::{
    ChatMessage, ChatRequest, ChatRole, ContentPart, FinishReason, Provider, ProviderRegistry,
    StreamEvent, ToolCall, ToolDefinition as ProviderToolDefinition,
};
use smutje_sandbox::Sandbox;
use smutje_tools::{
    DiagnosticsProvider, SubagentRunner, TodoStore, ToolContext,
    ToolDefinition as LocalToolDefinition, ToolOutput, ToolRegistry,
};
use uuid::Uuid;

use crate::{
    cancellation::Cancellation,
    context::{ContextBudget, SUMMARY_PROMPT, transcript},
    error::{AgentError, Result},
    permissions::PermissionEngine,
    prompt::{PromptParts, build_system_prompt},
    store::{AgentStore, NewAgentMessage},
};

/// Tuning knobs for the loop.
#[derive(Debug, Clone)]
pub struct LoopSettings {
    /// Maximum model calls before the turn is stopped.
    pub max_steps: usize,
    /// Fraction of the context window at which compaction starts.
    pub compaction_threshold: f32,
    /// Model used when neither the session, the agent, nor the config names one.
    pub default_model: Option<String>,
    /// Model used for titles and conversation summaries.
    ///
    /// `crates/config` has carried this field since the config landed, but
    /// nothing read it, so summaries always ran on the conversation's model. A
    /// reasoning model can spend a small output budget thinking and return no
    /// prose at all — an empty summary — which is what made the omission
    /// visible. Resolved like any other model reference; when it does not
    /// resolve, the turn warns and summarises with the session's model.
    pub small_model: Option<String>,
    /// Whether the `task` tool may spawn subagents.
    pub allow_subagents: bool,
    /// Maximum nesting depth for subagents.
    pub max_subagent_depth: usize,
}

impl Default for LoopSettings {
    fn default() -> Self {
        Self {
            max_steps: 40,
            compaction_threshold: 0.8,
            default_model: None,
            small_model: None,
            allow_subagents: true,
            max_subagent_depth: 2,
        }
    }
}

/// Shared services every turn needs.
#[derive(Clone)]
pub struct AgentRuntime {
    /// Provider registry.
    pub providers: Arc<ProviderRegistry>,
    /// Tool registry.
    pub tools: Arc<ToolRegistry>,
    /// Permission engine.
    pub permissions: Arc<PermissionEngine>,
    /// Persistence boundary.
    pub store: Arc<dyn AgentStore>,
    /// Sandbox used by the bash tool.
    pub sandbox: Arc<dyn Sandbox>,
    /// Loaded OpenCode-compatible configuration.
    pub config: Arc<LoadedConfig>,
    /// Todo state, shared across turns of a session.
    pub todos: Arc<dyn TodoStore>,
    /// Loop settings.
    pub settings: LoopSettings,
    /// Language-server diagnostics collected after file edits.
    pub diagnostics: Option<Arc<dyn DiagnosticsProvider>>,
}

impl std::fmt::Debug for AgentRuntime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AgentRuntime")
            .field("settings", &self.settings)
            .finish_non_exhaustive()
    }
}

/// Result of one completed turn.
#[derive(Debug, Clone)]
pub struct TurnResult {
    /// Text of the last assistant message.
    pub text: String,
    /// Accumulated usage of all model calls in the turn.
    pub usage: TokenUsage,
    /// Number of model calls performed.
    pub steps: usize,
    /// Reason the final model call stopped.
    pub finish_reason: FinishReason,
    /// Every message persisted during the turn, oldest first.
    pub messages: Vec<Message>,
}

/// Runs one session's turns.
#[derive(Clone)]
pub struct AgentLoop {
    runtime: AgentRuntime,
    session: Session,
    project_name: String,
    workspace: PathBuf,
    depth: usize,
    cancellation: Arc<Cancellation>,
}

impl AgentLoop {
    /// Builds a loop for a session.
    #[must_use]
    pub fn new(
        runtime: AgentRuntime,
        session: Session,
        project_name: impl Into<String>,
        workspace: impl Into<PathBuf>,
    ) -> Self {
        Self {
            runtime,
            session,
            project_name: project_name.into(),
            workspace: workspace.into(),
            depth: 0,
            cancellation: Arc::new(Cancellation::new()),
        }
    }

    /// Attaches a cancellation token the caller can signal to stop the turn.
    ///
    /// Without this builder the loop uses a fresh, never-cancelled token, so
    /// every existing caller keeps its behaviour.
    #[must_use]
    pub fn with_cancellation(mut self, cancellation: Arc<Cancellation>) -> Self {
        self.cancellation = cancellation;
        self
    }

    /// Runs the turn that answers the latest user message.
    pub async fn run(&self) -> Result<TurnResult> {
        self.runtime
            .store
            .set_session_status(self.session.id, SessionStatus::Active)
            .await?;
        let result = self.run_inner().await;
        if let Err(error) = self
            .runtime
            .store
            .set_session_status(self.session.id, SessionStatus::Idle)
            .await
        {
            tracing::warn!(%error, "failed to reset session status");
        }
        result
    }

    async fn run_inner(&self) -> Result<TurnResult> {
        let mut messages = self.runtime.store.load_messages(self.session.id).await?;
        if !messages.iter().any(|m| m.role == MessageRole::User) {
            return Err(AgentError::Invalid(
                "session has no user message to answer".into(),
            ));
        }

        let agent = self.select_agent(self.session.agent.as_deref())?;
        let model_id = self.resolve_model_id(&agent)?;
        let (provider, model_info) = self.resolve_provider(&model_id).await?;
        let qualified_model = model_info.qualified_id();

        let budget = ContextBudget::new(
            model_info.context_window,
            model_info.max_output_tokens,
            self.runtime.settings.compaction_threshold,
        );
        let mut summary: Option<String> = None;
        let mut usage = TokenUsage::default();
        let mut final_text = String::new();
        let mut finish_reason = FinishReason::Stop;
        let mut persisted = Vec::new();
        let mut steps = 0;

        while steps < self.runtime.settings.max_steps {
            steps += 1;

            // Before any work: a turn cancelled while the previous step's
            // tools ran must not start another model call.
            if self.cancellation.is_cancelled() {
                return Err(AgentError::Cancelled);
            }

            let system =
                self.system_prompt(&agent, &qualified_model, &messages, summary.as_deref());
            if budget.should_compact(&system, &messages) {
                let (older, recent) = budget.split_for_compaction(&messages);
                if !older.is_empty() {
                    // Summaries run on `small_model` when the config names one:
                    // the conversation's model may be a reasoning model that
                    // spends a small output budget before writing anything.
                    let (summary_provider, summary_model) =
                        self.summary_target(&provider, &model_info).await;
                    let text = summarize(summary_provider, &summary_model, older).await?;
                    let removed = u32::try_from(older.len()).unwrap_or(u32::MAX);
                    self.runtime
                        .store
                        .append_event(
                            self.session.id,
                            EventPayload::SessionCompacted {
                                summary: text.clone(),
                                removed_messages: removed,
                            },
                        )
                        .await?;
                    summary = Some(text);
                    messages = recent.to_vec();
                    tracing::debug!(removed, "compacted conversation");
                }
            }

            let request = ChatRequest {
                model: model_info.id.clone(),
                system: Some(self.system_prompt(
                    &agent,
                    &qualified_model,
                    &messages,
                    summary.as_deref(),
                )),
                messages: messages.iter().filter_map(to_provider_message).collect(),
                tools: self.tool_definitions(&agent),
                temperature: agent.temperature,
                max_output_tokens: Some(
                    model_info.max_output_tokens.min(u64::from(u32::MAX)) as u32
                ),
            };

            let (assistant_message, event) = self
                .runtime
                .store
                .append_message(
                    self.session.id,
                    NewAgentMessage::new(MessageRole::Assistant, Vec::new()),
                )
                .await?;
            persisted.push(assistant_message.clone());
            let _ = event;
            let assistant_id = assistant_message.id;
            let text_part = new_part_id();
            let reasoning_part = new_part_id();

            let mut text = String::new();
            let mut reasoning = String::new();
            let mut tool_calls = Vec::new();
            let mut stream = provider.stream(request);
            let mut cancelled = false;
            loop {
                let next = tokio::select! {
                    biased;
                    () = self.cancellation.cancelled() => {
                        cancelled = true;
                        break;
                    }
                    item = stream.next() => item,
                };
                let Some(item) = next else {
                    break;
                };
                match item? {
                    StreamEvent::TextDelta(delta) => {
                        text.push_str(&delta);
                        self.emit_delta(assistant_id, text_part, delta).await?;
                    }
                    StreamEvent::ReasoningDelta(delta) => {
                        reasoning.push_str(&delta);
                        self.emit_delta(assistant_id, reasoning_part, delta).await?;
                    }
                    StreamEvent::ToolCall(call) => tool_calls.push(call),
                    StreamEvent::Usage(call_usage) => {
                        usage = usage.saturating_add(call_usage);
                        self.runtime
                            .store
                            .append_event(
                                self.session.id,
                                EventPayload::Usage {
                                    model: qualified_model.clone(),
                                    usage: call_usage,
                                },
                            )
                            .await?;
                    }
                    StreamEvent::Finish(reason) => finish_reason = reason,
                }
            }

            let mut parts = Vec::new();
            if !reasoning.trim().is_empty() {
                parts.push(Part::Reasoning {
                    id: reasoning_part,
                    text: reasoning,
                });
            }
            if !text.is_empty() {
                parts.push(Part::Text {
                    id: text_part,
                    text: text.clone(),
                });
            }
            for call in &tool_calls {
                parts.push(Part::ToolCall {
                    id: new_part_id(),
                    call_id: call.id.clone(),
                    tool: call.name.clone(),
                    input: call.input.clone(),
                });
            }
            let updated = self
                .runtime
                .store
                .update_message(assistant_id, parts)
                .await?;
            self.runtime
                .store
                .append_event(
                    self.session.id,
                    EventPayload::MessageUpdated {
                        message: updated.clone(),
                    },
                )
                .await?;
            final_text.clone_from(&text);
            messages.push(updated.clone());

            // A mid-stream cancel still commits what already streamed: the
            // partial assistant message and its deltas stay in the transcript,
            // and the turn stops before any tool runs.
            if cancelled {
                return Err(AgentError::Cancelled);
            }

            if tool_calls.is_empty() {
                break;
            }

            if self.cancellation.is_cancelled() {
                return Err(AgentError::Cancelled);
            }

            let mut results = Vec::with_capacity(tool_calls.len());
            for call in tool_calls {
                results.push(self.execute_tool(&agent, &call).await?);
            }
            let (tool_message, _) = self
                .runtime
                .store
                .append_message(
                    self.session.id,
                    NewAgentMessage::new(MessageRole::Tool, results),
                )
                .await?;
            persisted.push(tool_message.clone());
            messages.push(tool_message);

            if steps == self.runtime.settings.max_steps {
                return Err(AgentError::StepLimit(steps));
            }
        }

        Ok(TurnResult {
            text: final_text,
            usage,
            steps,
            finish_reason,
            messages: persisted,
        })
    }

    /// The model that writes conversation summaries.
    ///
    /// `small_model` when it resolves, the session's model otherwise. A
    /// misconfigured `small_model` must not turn a compaction into a failed
    /// turn, so a resolution failure is a warning and a fallback rather than an
    /// error.
    async fn summary_target(
        &self,
        provider: &Arc<dyn Provider>,
        model: &smutje_protocol::ModelInfo,
    ) -> (Arc<dyn Provider>, smutje_protocol::ModelInfo) {
        let Some(small) = self.runtime.settings.small_model.as_deref() else {
            return (provider.clone(), model.clone());
        };
        match self.runtime.providers.resolve(small).await {
            Ok(resolved) => resolved,
            Err(error) => {
                tracing::warn!(
                    %error,
                    model = small,
                    "small_model did not resolve; summarising with the session model"
                );
                (provider.clone(), model.clone())
            }
        }
    }

    async fn resolve_provider(
        &self,
        model_id: &str,
    ) -> Result<(Arc<dyn Provider>, smutje_protocol::ModelInfo)> {
        match self.runtime.providers.resolve(model_id).await {
            Ok(resolved) => Ok(resolved),
            Err(error) => {
                let Some((provider_id, model)) = model_id.split_once('/') else {
                    return Err(AgentError::UnknownModel(model_id.to_string()));
                };
                let Some(provider) = self.runtime.providers.get(provider_id) else {
                    return Err(AgentError::UnknownModel(model_id.to_string()));
                };
                tracing::debug!(%error, %model_id, "synthesising model metadata");
                Ok((
                    provider,
                    smutje_protocol::ModelInfo {
                        provider: provider_id.to_string(),
                        id: model.to_string(),
                        name: model.to_string(),
                        context_window: smutje_providers::default_context_window(provider_id),
                        max_output_tokens: 8_192,
                        supports_tools: true,
                        supports_reasoning: false,
                        cost: None,
                    },
                ))
            }
        }
    }

    fn select_agent(&self, name: Option<&str>) -> Result<AgentDefinition> {
        let name = name.unwrap_or_else(|| self.runtime.config.default_agent());
        self.runtime
            .config
            .agents
            .get(name)
            .cloned()
            .ok_or_else(|| AgentError::UnknownAgent(name.to_string()))
    }

    fn resolve_model_id(&self, agent: &AgentDefinition) -> Result<String> {
        pick_model_id(
            self.session.model.as_deref(),
            agent.model.as_deref(),
            self.runtime.config.config.model.as_deref(),
            self.runtime.settings.default_model.as_deref(),
        )
        .ok_or(AgentError::NoModel)
    }

    fn system_prompt(
        &self,
        agent: &AgentDefinition,
        model: &str,
        messages: &[Message],
        summary: Option<&str>,
    ) -> String {
        let mut instructions: Vec<InstructionFile> = self.runtime.config.instructions.clone();
        for message in messages {
            if message.role == MessageRole::System {
                instructions.push(InstructionFile {
                    path: PathBuf::from("<session>"),
                    content: message.text(),
                });
            }
        }
        let mut prompt = build_system_prompt(&PromptParts {
            agent,
            instructions: &instructions,
            project_name: &self.project_name,
            workspace: &self.workspace,
            model,
            subagent: self.depth > 0,
        });
        if let Some(summary) = summary {
            prompt.push_str("\n\n# Summary of earlier conversation\n\n");
            prompt.push_str(summary);
        }
        prompt
    }

    fn tool_definitions(&self, agent: &AgentDefinition) -> Vec<ProviderToolDefinition> {
        self.runtime
            .tools
            .definitions()
            .into_iter()
            .filter(|definition| tool_allowed(agent, &definition.name))
            .map(provider_tool_definition)
            .collect()
    }

    async fn execute_tool(&self, agent: &AgentDefinition, call: &ToolCall) -> Result<Part> {
        let Some(tool) = self.runtime.tools.get(&call.name) else {
            return Ok(tool_result(
                call,
                format!("unknown tool `{}`", call.name),
                true,
                None,
            ));
        };
        if !tool_allowed(agent, &call.name) {
            return Ok(tool_result(
                call,
                format!(
                    "tool `{}` is disabled for agent `{}`",
                    call.name, agent.name
                ),
                true,
                None,
            ));
        }

        let patterns = permission_patterns(&call.name, &call.input);
        let description = describe_call(&call.name, &call.input);
        let decision = self
            .runtime
            .permissions
            .authorize(self.session.id, &call.name, patterns, description)
            .await?;
        if !decision.is_allow() {
            return Ok(tool_result(
                call,
                format!("permission denied by the user ({decision:?})"),
                true,
                None,
            ));
        }

        let before = self.read_before_file(call).await;
        let context = ToolContext {
            root: self.workspace.clone(),
            sandbox: self.runtime.sandbox.clone(),
            session_id: self.session.id,
            todos: self.runtime.todos.clone(),
            subagent: self.subagent_runner(),
        };

        match tool.execute(&context, call.input.clone()).await {
            Ok(ToolOutput {
                output,
                is_error,
                metadata,
            }) => {
                if !is_error {
                    self.emit_file_diff(before).await?;
                    self.append_diagnostics(call, output, metadata).await
                } else {
                    Ok(tool_result(call, output, true, metadata))
                }
            }
            Err(error) => Ok(tool_result(
                call,
                format!("tool error: {error}"),
                true,
                None,
            )),
        }
    }

    async fn read_before_file(&self, call: &ToolCall) -> Option<BeforeFile> {
        if !is_file_tool(&call.name) {
            return None;
        }
        let relative = call
            .input
            .get("path")
            .or_else(|| call.input.get("filePath"))
            .and_then(serde_json::Value::as_str)?;
        let path = safe_relative_path(&self.workspace, relative)?;
        let content = tokio::fs::read_to_string(&path).await.ok();
        Some(BeforeFile {
            path,
            relative: relative.to_string(),
            content,
        })
    }

    async fn emit_file_diff(&self, before: Option<BeforeFile>) -> Result<()> {
        let Some(before) = before else {
            return Ok(());
        };
        let Ok(after) = tokio::fs::read_to_string(&before.path).await else {
            return Ok(());
        };
        let previous = before.content.unwrap_or_default();
        if previous == after {
            return Ok(());
        }
        let patch = diffy::create_patch(&previous, &after).to_string();
        let (additions, deletions) = count_patch_lines(&patch);
        self.runtime
            .store
            .append_event(
                self.session.id,
                EventPayload::FileDiff {
                    path: before.relative,
                    patch,
                    additions,
                    deletions,
                },
            )
            .await?;
        Ok(())
    }

    /// Collects language-server diagnostics for successful file edits and
    /// appends them to the tool result the model sees.
    async fn append_diagnostics(
        &self,
        call: &ToolCall,
        mut output: String,
        metadata: Option<serde_json::Value>,
    ) -> Result<Part> {
        if !matches!(call.name.as_str(), "write" | "edit" | "multiedit" | "patch") {
            return Ok(tool_result(call, output, false, metadata));
        }
        let Some(provider) = &self.runtime.diagnostics else {
            return Ok(tool_result(call, output, false, metadata));
        };
        let Some(relative) = call
            .input
            .get("path")
            .or_else(|| call.input.get("filePath"))
            .and_then(serde_json::Value::as_str)
        else {
            return Ok(tool_result(call, output, false, metadata));
        };
        let path = safe_relative_path(&self.workspace, relative);
        let Some(path) = path else {
            return Ok(tool_result(call, output, false, metadata));
        };
        let content = match tokio::fs::read_to_string(&path).await {
            Ok(content) => content,
            Err(_) => return Ok(tool_result(call, output, false, metadata)),
        };

        let diagnostics = provider.diagnostics_for(&path, &content).await;
        if diagnostics.is_empty() {
            return Ok(tool_result(call, output, false, metadata));
        }
        output.push_str("\n\nLanguage server diagnostics:\n");
        for diagnostic in &diagnostics {
            output.push_str(&diagnostic.to_string());
            output.push('\n');
        }
        let metadata = merge_diagnostics(metadata, &diagnostics);
        Ok(tool_result(call, output, false, metadata))
    }

    fn subagent_runner(&self) -> Option<Arc<dyn SubagentRunner>> {
        if !self.runtime.settings.allow_subagents
            || self.depth + 1 > self.runtime.settings.max_subagent_depth
        {
            return None;
        }
        Some(Arc::new(SubagentRunnerImpl {
            runtime: self.runtime.clone(),
            session: self.session.clone(),
            project_name: self.project_name.clone(),
            workspace: self.workspace.clone(),
            depth: self.depth + 1,
            cancellation: self.cancellation.clone(),
        }))
    }

    async fn emit_delta(
        &self,
        message_id: MessageId,
        part_id: PartId,
        delta: String,
    ) -> Result<()> {
        self.runtime
            .store
            .append_event(
                self.session.id,
                EventPayload::PartDelta {
                    message_id,
                    part_id,
                    delta,
                },
            )
            .await?;
        Ok(())
    }

    /// Runs a nested agent with its own ephemeral conversation and returns the
    /// final text. Used by the `task` tool.
    pub async fn run_subagent(&self, agent_name: &str, prompt: &str) -> Result<String> {
        let agent = self
            .runtime
            .config
            .agents
            .get(agent_name)
            .cloned()
            .ok_or_else(|| AgentError::UnknownAgent(agent_name.to_string()))?;
        let model_id = self.resolve_model_id(&agent)?;
        let (provider, model_info) = self.resolve_provider(&model_id).await?;
        let qualified_model = model_info.qualified_id();
        let system = build_system_prompt(&PromptParts {
            agent: &agent,
            instructions: &self.runtime.config.instructions,
            project_name: &self.project_name,
            workspace: &self.workspace,
            model: &qualified_model,
            subagent: true,
        });

        let mut messages = vec![ChatMessage {
            role: ChatRole::User,
            parts: vec![ContentPart::Text(prompt.to_string())],
        }];
        let mut last_text = String::new();

        for _ in 0..self.runtime.settings.max_steps {
            let request = ChatRequest {
                model: model_info.id.clone(),
                system: Some(system.clone()),
                messages: messages.clone(),
                tools: self.tool_definitions(&agent),
                temperature: agent.temperature,
                max_output_tokens: Some(
                    model_info.max_output_tokens.min(u64::from(u32::MAX)) as u32
                ),
            };
            let collected = collect_turn(provider.clone(), request).await?;
            let (text, tool_calls) = (collected.text, collected.calls);
            last_text.clone_from(&text);
            if tool_calls.is_empty() {
                return Ok(last_text);
            }

            messages.push(ChatMessage {
                role: ChatRole::Assistant,
                parts: std::iter::once(ContentPart::Text(text))
                    .filter(|part| !matches!(part, ContentPart::Text(t) if t.is_empty()))
                    .chain(tool_calls.iter().cloned().map(ContentPart::ToolCall))
                    .collect(),
            });

            let mut results = Vec::new();
            for call in tool_calls {
                let part = self.execute_tool(&agent, &call).await?;
                if let Part::ToolResult {
                    call_id,
                    output,
                    is_error,
                    ..
                } = part
                {
                    let mut content = output;
                    if is_error {
                        content = format!("error: {content}");
                    }
                    results.push(ContentPart::ToolResult { call_id, content });
                }
            }
            messages.push(ChatMessage {
                role: ChatRole::Tool,
                parts: results,
            });
        }
        Ok(last_text)
    }
}

struct SubagentRunnerImpl {
    runtime: AgentRuntime,
    session: Session,
    project_name: String,
    workspace: PathBuf,
    depth: usize,
    cancellation: Arc<Cancellation>,
}

impl SubagentRunner for SubagentRunnerImpl {
    fn run<'a>(
        &'a self,
        agent: &'a str,
        prompt: &'a str,
    ) -> std::pin::Pin<
        Box<
            dyn std::future::Future<Output = std::result::Result<String, smutje_tools::ToolError>>
                + Send
                + 'a,
        >,
    > {
        Box::pin(async move {
            let session = Session {
                agent: Some(agent.to_string()),
                ..self.session.clone()
            };
            let loop_ = AgentLoop {
                runtime: self.runtime.clone(),
                session,
                project_name: self.project_name.clone(),
                workspace: self.workspace.clone(),
                depth: self.depth,
                cancellation: self.cancellation.clone(),
            };
            loop_
                .run_subagent(agent, prompt)
                .await
                .map_err(|error| smutje_tools::ToolError::Other(error.to_string()))
        })
    }
}

/// What one non-streaming-into-the-loop call produced.
struct Collected {
    text: String,
    calls: Vec<ToolCall>,
    finish: Option<FinishReason>,
    usage: TokenUsage,
}

async fn collect_turn(provider: Arc<dyn Provider>, request: ChatRequest) -> Result<Collected> {
    let mut collected = Collected {
        text: String::new(),
        calls: Vec::new(),
        finish: None,
        usage: TokenUsage::default(),
    };
    let mut stream = provider.stream(request);
    while let Some(item) = stream.next().await {
        match item? {
            StreamEvent::TextDelta(delta) => collected.text.push_str(&delta),
            StreamEvent::ToolCall(call) => collected.calls.push(call),
            StreamEvent::Finish(reason) => collected.finish = Some(reason),
            StreamEvent::Usage(call_usage) => {
                collected.usage = collected.usage.saturating_add(call_usage);
            }
            StreamEvent::ReasoningDelta(_) => {}
        }
    }
    Ok(collected)
}

async fn summarize(
    provider: Arc<dyn Provider>,
    model: &smutje_protocol::ModelInfo,
    messages: &[Message],
) -> Result<String> {
    // The provider is asked with the **resolved** model id, never the
    // `provider/model` reference. A qualified string reaches an OpenAI-
    // compatible endpoint verbatim and it answers 404 `model
    // "ollama/..." not found` — a failure that only shows up once the
    // conversation is long enough to compact, which is why it looked like a
    // per-message problem (2026-11-26).
    // A reasoning model spends output tokens before it writes prose, so a
    // 1 024-token cap can be entirely consumed by thinking and the summary
    // arrives empty. Ask for up to 4 096 — the model's own advertised maximum is
    // the ceiling, because asking for more than it can emit is a 400 on some
    // endpoints.
    let budget = if model.max_output_tokens == 0 {
        1_024
    } else {
        model.max_output_tokens.min(4_096)
    } as u32;
    let request = ChatRequest {
        model: model.id.clone(),
        system: Some(SUMMARY_PROMPT.to_string()),
        messages: vec![ChatMessage {
            role: ChatRole::User,
            parts: vec![ContentPart::Text(transcript(messages))],
        }],
        tools: Vec::new(),
        temperature: Some(0.0),
        max_output_tokens: Some(budget),
    };
    let collected = collect_turn(provider, request).await?;
    if collected.text.trim().is_empty() {
        // Say what arrived, not just that nothing did: an operator reading this
        // needs to know whether the budget ran out on reasoning, the model
        // stopped for another reason, or the endpoint answered nothing at all.
        return Err(AgentError::Invalid(format!(
            "compaction produced an empty summary (model {}, budget {budget} output tokens, finish {:?}, {} output tokens billed); a reasoning model can spend the budget before writing prose — set `small_model` in the OpenCode config to a non-reasoning model, or give it a larger output limit",
            model.id, collected.finish, collected.usage.output_tokens
        )));
    }
    Ok(collected.text)
}

fn to_provider_message(message: &Message) -> Option<ChatMessage> {
    let role = match message.role {
        MessageRole::User => ChatRole::User,
        MessageRole::Assistant => ChatRole::Assistant,
        MessageRole::Tool => ChatRole::Tool,
        MessageRole::System => return None,
    };
    let parts = message
        .parts
        .iter()
        .filter_map(|part| match part {
            Part::Text { text, .. } if !text.is_empty() => Some(ContentPart::Text(text.clone())),
            Part::ToolCall {
                call_id,
                tool,
                input,
                ..
            } => Some(ContentPart::ToolCall(ToolCall {
                id: call_id.clone(),
                name: tool.clone(),
                input: input.clone(),
            })),
            Part::ToolResult {
                call_id, output, ..
            } => Some(ContentPart::ToolResult {
                call_id: call_id.clone(),
                content: output.clone(),
            }),
            _ => None,
        })
        .collect::<Vec<_>>();
    if parts.is_empty() {
        return None;
    }
    Some(ChatMessage { role, parts })
}

fn tool_result(
    call: &ToolCall,
    output: String,
    is_error: bool,
    metadata: Option<serde_json::Value>,
) -> Part {
    Part::ToolResult {
        id: new_part_id(),
        call_id: call.id.clone(),
        tool: call.name.clone(),
        output,
        is_error,
        metadata,
    }
}

struct BeforeFile {
    path: std::path::PathBuf,
    relative: String,
    content: Option<String>,
}

fn is_file_tool(name: &str) -> bool {
    matches!(name, "write" | "edit" | "multiedit" | "patch")
}

fn count_patch_lines(patch: &str) -> (u32, u32) {
    let mut additions = 0_u32;
    let mut deletions = 0_u32;
    for line in patch.lines() {
        if line.starts_with("+++") || line.starts_with("---") {
            continue;
        }
        if line.starts_with('+') {
            additions = additions.saturating_add(1);
        } else if line.starts_with('-') {
            deletions = deletions.saturating_add(1);
        }
    }
    (additions, deletions)
}

fn safe_relative_path(root: &std::path::Path, relative: &str) -> Option<std::path::PathBuf> {
    use std::path::Component;
    let relative = std::path::Path::new(relative);
    if relative.is_absolute() {
        return None;
    }
    if relative
        .components()
        .any(|component| !matches!(component, Component::Normal(_) | Component::CurDir))
    {
        return None;
    }
    Some(root.join(relative))
}

fn merge_diagnostics(
    metadata: Option<serde_json::Value>,
    diagnostics: &[smutje_tools::FileDiagnostic],
) -> Option<serde_json::Value> {
    let mut object = match metadata {
        Some(serde_json::Value::Object(map)) => map,
        _ => serde_json::Map::new(),
    };
    object.insert(
        "diagnostics".to_string(),
        serde_json::to_value(diagnostics).unwrap_or_default(),
    );
    Some(serde_json::Value::Object(object))
}

fn new_part_id() -> PartId {
    PartId::from_uuid(Uuid::new_v4())
}

fn tool_allowed(agent: &AgentDefinition, name: &str) -> bool {
    agent
        .tools
        .as_ref()
        .and_then(|tools| tools.get(name))
        .copied()
        .unwrap_or(true)
}

fn permission_patterns(tool: &str, input: &serde_json::Value) -> Vec<String> {
    let field = |name: &str| {
        input
            .get(name)
            .and_then(serde_json::Value::as_str)
            .map(str::to_string)
    };
    match tool {
        "bash" => field("command").into_iter().collect(),
        "read" | "write" | "edit" | "multiedit" | "patch" => field("path")
            .or_else(|| field("filePath"))
            .into_iter()
            .collect(),
        "webfetch" => field("url").into_iter().collect(),
        "glob" | "grep" => field("pattern").into_iter().collect(),
        "task" => field("subagent_type")
            .or_else(|| field("description"))
            .into_iter()
            .collect(),
        _ => Vec::new(),
    }
}

fn describe_call(tool: &str, input: &serde_json::Value) -> String {
    let field = |name: &str| input.get(name).and_then(serde_json::Value::as_str);
    match tool {
        "bash" => format!("run `{}`", field("command").unwrap_or("a command")),
        "read" => format!("read {}", field("path").unwrap_or("a file")),
        "write" => format!("write {}", field("path").unwrap_or("a file")),
        "edit" | "multiedit" | "patch" => {
            format!("edit {}", field("path").unwrap_or("a file"))
        }
        "webfetch" => format!("fetch {}", field("url").unwrap_or("a URL")),
        "task" => format!(
            "start subagent {}",
            field("subagent_type").unwrap_or("task")
        ),
        other => format!("use tool `{other}`"),
    }
}

fn provider_tool_definition(definition: LocalToolDefinition) -> ProviderToolDefinition {
    ProviderToolDefinition {
        name: definition.name,
        description: definition.description,
        input_schema: definition.input_schema,
    }
}

/// Model resolution precedence: the session's own choice, then the agent's,
/// then the config's, then the server default.
///
/// The session wins so a model written by `PATCH /api/v1/sessions/{id}` applies
/// to the next turn. The running turn resolved its model once at start and
/// does not read the row again, so a mid-turn choice cannot change it.
fn pick_model_id(
    session: Option<&str>,
    agent: Option<&str>,
    config: Option<&str>,
    default: Option<&str>,
) -> Option<String> {
    session.or(agent).or(config).or(default).map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use smutje_config::AgentMode;

    use super::*;

    #[test]
    fn permission_patterns_are_extracted() {
        assert_eq!(
            permission_patterns("bash", &serde_json::json!({"command": "git status"})),
            vec!["git status"]
        );
        assert_eq!(
            permission_patterns("edit", &serde_json::json!({"path": "src/lib.rs"})),
            vec!["src/lib.rs"]
        );
        assert!(permission_patterns("todowrite", &serde_json::json!({})).is_empty());
    }

    #[test]
    fn session_model_outranks_agent_config_and_default() {
        assert_eq!(
            pick_model_id(
                Some("session/model"),
                Some("agent/model"),
                Some("config/model"),
                Some("default/model"),
            ),
            Some("session/model".to_owned()),
            "a model chosen for the session must win over every fallback"
        );
        assert_eq!(
            pick_model_id(
                None,
                Some("agent/model"),
                Some("config/model"),
                Some("default/model"),
            ),
            Some("agent/model".to_owned())
        );
        assert_eq!(
            pick_model_id(None, None, Some("config/model"), Some("default/model")),
            Some("config/model".to_owned())
        );
        assert_eq!(
            pick_model_id(None, None, None, Some("default/model")),
            Some("default/model".to_owned())
        );
        assert_eq!(
            pick_model_id(None, None, None, None),
            None,
            "no level naming a model is NoModel"
        );
    }

    #[test]
    fn agent_tool_filter_respects_false_entries() {
        let mut agent = AgentDefinition {
            name: "plan".into(),
            description: None,
            mode: AgentMode::Primary,
            model: None,
            temperature: None,
            prompt: String::new(),
            tools: None,
            permission: None,
        };
        assert!(tool_allowed(&agent, "write"));
        agent.tools = Some([("write".to_string(), false)].into_iter().collect());
        assert!(!tool_allowed(&agent, "write"));
        assert!(tool_allowed(&agent, "read"));
    }
}
