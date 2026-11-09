// SPDX-License-Identifier: AGPL-3.0-or-later
//! Permission rules and the bridge to connected controllers.
//!
//! Rules follow OpenCode's shape: a permission entry per tool is either a
//! single action or a map of glob patterns to actions. When a rule resolves to
//! `ask`, the engine sends a [`PermissionRequest`] to the configured broker
//! (the server routes it to every connected controller) and waits for the
//! first answer.

use std::{collections::HashMap, sync::Arc};

use async_trait::async_trait;
use globset::Glob;
use smutje_config::{PermissionAction, PermissionConfig, PermissionRule};
use smutje_protocol::{SessionId, event::PermissionDecision};
use tokio::sync::Mutex;

use crate::error::Result;

/// A request for a human decision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermissionRequest {
    /// Session the request belongs to.
    pub session_id: SessionId,
    /// Tool that wants to run.
    pub tool: String,
    /// Values the rules were matched against (command, path, URL, ...).
    pub patterns: Vec<String>,
    /// Human readable description shown to the user.
    pub description: String,
}

impl PermissionRequest {
    /// Builds a request.
    #[must_use]
    pub fn new(
        session_id: SessionId,
        tool: impl Into<String>,
        patterns: Vec<String>,
        description: impl Into<String>,
    ) -> Self {
        Self {
            session_id,
            tool: tool.into(),
            patterns,
            description: description.into(),
        }
    }
}

/// Routes permission prompts to connected controllers.
#[async_trait]
pub trait PermissionBroker: Send + Sync {
    /// Asks for a decision. Implementations must guarantee that the first
    /// answer wins and that every caller eventually receives a decision.
    async fn ask(&self, request: PermissionRequest) -> PermissionDecision;
}

/// A broker that allows everything; used by tests and headless automation.
#[derive(Debug, Default)]
pub struct AllowAllBroker;

#[async_trait]
impl PermissionBroker for AllowAllBroker {
    async fn ask(&self, _request: PermissionRequest) -> PermissionDecision {
        PermissionDecision::AllowOnce
    }
}

/// A broker that denies everything.
#[derive(Debug, Default)]
pub struct DenyAllBroker;

#[async_trait]
impl PermissionBroker for DenyAllBroker {
    async fn ask(&self, _request: PermissionRequest) -> PermissionDecision {
        PermissionDecision::DenyOnce
    }
}

/// Evaluates configured rules and remembers session decisions.
pub struct PermissionEngine {
    rules: PermissionConfig,
    broker: Arc<dyn PermissionBroker>,
    remembered: Mutex<HashMap<(SessionId, String), PermissionAction>>,
}

impl std::fmt::Debug for PermissionEngine {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PermissionEngine")
            .field("rules", &self.rules)
            .finish_non_exhaustive()
    }
}

impl PermissionEngine {
    /// Builds an engine from OpenCode-compatible rules.
    pub fn new(rules: PermissionConfig, broker: Arc<dyn PermissionBroker>) -> Self {
        Self {
            rules,
            broker,
            remembered: Mutex::new(HashMap::new()),
        }
    }

    /// Returns the configured rules.
    #[must_use]
    pub fn rules(&self) -> &PermissionConfig {
        &self.rules
    }

    /// Resolves a rule to an action without asking anyone.
    ///
    /// Pattern rules pick the longest matching pattern; when nothing matches
    /// the action is `ask`.
    #[must_use]
    pub fn evaluate(&self, tool: &str, patterns: &[String]) -> PermissionAction {
        let Some(rule) = self.rules.get(tool).or_else(|| self.rules.get("*")) else {
            return PermissionAction::Ask;
        };
        match rule {
            PermissionRule::Action(action) => *action,
            PermissionRule::Patterns(map) => {
                let mut best: Option<(usize, PermissionAction)> = None;
                for (pattern, action) in map {
                    if pattern_matches(pattern, patterns) {
                        let score = pattern.len();
                        if best.is_none_or(|(current, _)| score > current) {
                            best = Some((score, *action));
                        }
                    }
                }
                best.map_or(PermissionAction::Ask, |(_, action)| action)
            }
        }
    }

    /// Authorises a tool call, asking the broker when the rules say `ask`.
    pub async fn authorize(
        &self,
        session_id: SessionId,
        tool: &str,
        patterns: Vec<String>,
        description: String,
    ) -> Result<PermissionDecision> {
        if let Some(action) = self
            .remembered
            .lock()
            .await
            .get(&(session_id, tool.to_string()))
            .copied()
        {
            return Ok(match action {
                PermissionAction::Allow => PermissionDecision::AllowSession,
                PermissionAction::Deny => PermissionDecision::DenySession,
                PermissionAction::Ask => PermissionDecision::DenyOnce,
            });
        }

        let decision = match self.evaluate(tool, &patterns) {
            PermissionAction::Allow => PermissionDecision::AllowOnce,
            PermissionAction::Deny => PermissionDecision::DenyOnce,
            PermissionAction::Ask => {
                let request = PermissionRequest::new(session_id, tool, patterns, description);
                let decision = self.broker.ask(request).await;
                match decision {
                    PermissionDecision::AllowSession | PermissionDecision::AllowAlways => {
                        self.remembered
                            .lock()
                            .await
                            .insert((session_id, tool.to_string()), PermissionAction::Allow);
                    }
                    PermissionDecision::DenySession | PermissionDecision::DenyAlways => {
                        self.remembered
                            .lock()
                            .await
                            .insert((session_id, tool.to_string()), PermissionAction::Deny);
                    }
                    PermissionDecision::AllowOnce | PermissionDecision::DenyOnce => {}
                }
                decision
            }
        };
        Ok(decision)
    }

    /// Forgets remembered decisions, for example when a session ends.
    pub async fn forget_session(&self, session_id: SessionId) {
        self.remembered
            .lock()
            .await
            .retain(|(session, _), _| *session != session_id);
    }
}

fn pattern_matches(rule_pattern: &str, values: &[String]) -> bool {
    if rule_pattern == "*" {
        return true;
    }
    if values.iter().any(|value| value == rule_pattern) {
        return true;
    }
    let Ok(glob) = Glob::new(rule_pattern) else {
        return false;
    };
    let matcher = glob.compile_matcher();
    values.iter().any(|value| matcher.is_match(value))
}

#[cfg(test)]
mod tests {
    use std::sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    };

    use smutje_config::PermissionAction;

    use super::*;

    fn rules() -> PermissionConfig {
        let mut rules = PermissionConfig::new();
        rules.insert(
            "read".into(),
            PermissionRule::Action(PermissionAction::Allow),
        );
        rules.insert(
            "edit".into(),
            PermissionRule::Action(PermissionAction::Deny),
        );
        let mut bash = std::collections::BTreeMap::new();
        bash.insert("git *".to_string(), PermissionAction::Allow);
        bash.insert("*".to_string(), PermissionAction::Ask);
        rules.insert("bash".into(), PermissionRule::Patterns(bash));
        rules
    }

    fn session() -> SessionId {
        SessionId::from_uuid(uuid::Uuid::new_v4())
    }

    #[derive(Default)]
    struct CountingBroker {
        calls: AtomicUsize,
        answer: Mutex<Option<PermissionDecision>>,
    }

    #[async_trait]
    impl PermissionBroker for CountingBroker {
        async fn ask(&self, request: PermissionRequest) -> PermissionDecision {
            assert!(!request.description.is_empty());
            self.calls.fetch_add(1, Ordering::SeqCst);
            self.answer
                .lock()
                .await
                .unwrap_or(PermissionDecision::AllowOnce)
        }
    }

    #[test]
    fn static_rules_resolve() {
        let engine = PermissionEngine::new(rules(), Arc::new(AllowAllBroker));
        assert_eq!(engine.evaluate("read", &[]), PermissionAction::Allow);
        assert_eq!(engine.evaluate("edit", &[]), PermissionAction::Deny);
        assert_eq!(engine.evaluate("mystery", &[]), PermissionAction::Ask);
    }

    #[test]
    fn patterns_pick_the_longest_match() {
        let engine = PermissionEngine::new(rules(), Arc::new(AllowAllBroker));
        assert_eq!(
            engine.evaluate("bash", &["git status".into()]),
            PermissionAction::Allow
        );
        assert_eq!(
            engine.evaluate("bash", &["rm -rf /".into()]),
            PermissionAction::Ask
        );
    }

    #[tokio::test]
    async fn allow_rules_do_not_ask() {
        let broker = Arc::new(CountingBroker::default());
        let engine = PermissionEngine::new(rules(), broker.clone());
        let decision = engine
            .authorize(session(), "read", vec![], "read a file".into())
            .await
            .unwrap();
        assert_eq!(decision, PermissionDecision::AllowOnce);
        assert_eq!(broker.calls.load(Ordering::SeqCst), 0);
    }

    #[tokio::test]
    async fn ask_rules_use_the_broker() {
        let broker = Arc::new(CountingBroker::default());
        let engine = PermissionEngine::new(rules(), broker.clone());
        let decision = engine
            .authorize(
                session(),
                "bash",
                vec!["make test".into()],
                "run tests".into(),
            )
            .await
            .unwrap();
        assert!(decision.is_allow());
        assert_eq!(broker.calls.load(Ordering::SeqCst), 1);
    }

    #[tokio::test]
    async fn session_decisions_are_remembered() {
        let broker = Arc::new(CountingBroker::default());
        *broker.answer.lock().await = Some(PermissionDecision::AllowSession);
        let engine = PermissionEngine::new(rules(), broker.clone());
        let session_id = session();

        let first = engine
            .authorize(session_id, "bash", vec!["make".into()], "run".into())
            .await
            .unwrap();
        assert_eq!(first, PermissionDecision::AllowSession);
        let second = engine
            .authorize(session_id, "bash", vec!["make".into()], "run".into())
            .await
            .unwrap();
        assert_eq!(second, PermissionDecision::AllowSession);
        assert_eq!(broker.calls.load(Ordering::SeqCst), 1);

        engine.forget_session(session_id).await;
        engine
            .authorize(session_id, "bash", vec!["make".into()], "run".into())
            .await
            .unwrap();
        assert_eq!(broker.calls.load(Ordering::SeqCst), 2);
    }
}
