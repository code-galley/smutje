// SPDX-License-Identifier: AGPL-3.0-or-later
//! The executor switcher and handoff progress (`docs/ui-design.md` §4.4).
//!
//! Opened from the status bar's executor pill or the command palette. It lists
//! the server plus every capable device, moves the session on confirm, and
//! then shows the handoff steps while the server works through them.

use egui::{Context, RichText, Window};
use smutje_protocol::{ExecutorInfo, ExecutorState, ExecutorTarget, HandoffState, HandoffStep};

use crate::{
    app::ClientApp,
    components,
    state::Dialog,
    task, theme,
    theme::space,
    ui::{
        executor_option::{ExecutorOption, ExecutorState as OptionState},
        primitives,
        progress_steps::{ProgressSteps, StepState},
    },
};

impl ClientApp {
    /// Opens the switcher and refreshes the executor list.
    pub fn open_executor_switcher(&mut self) {
        self.dialog = Dialog::Executors;
        self.executors.selected = self.current_executor_target();
        self.load_executors();
    }

    /// Fetches the executors this account can move the session to.
    pub fn load_executors(&mut self) {
        let api = self.api.clone();
        self.executors.pending = task::spawn(async move { api.executors().await });
    }

    /// Where the open session runs right now.
    #[must_use]
    pub fn current_executor_target(&self) -> ExecutorTarget {
        let device = self
            .session
            .executor
            .as_ref()
            .and_then(|status| status.device_id)
            .or_else(|| {
                self.selected_session_meta()
                    .and_then(|session| session.executor_device_id)
            });
        ExecutorTarget::from_device(device)
    }

    /// Polls the executor list and the move request.
    pub fn poll_executors(&mut self, _ctx: &Context) {
        if let Some(result) = task::take_ready(&mut self.executors.pending) {
            match result {
                Ok(items) => self.executors.items = items,
                Err(error) => {
                    self.note_error(&error);
                    self.toast_error(format!("Could not list executors: {error}"));
                }
            }
        }
        if let Some(result) = task::take_ready(&mut self.executors.move_pending) {
            match result {
                Ok(session) => {
                    self.toast_info(match session.executor_device_id {
                        Some(_) => "Session moved.",
                        None => "Session runs on the server.",
                    });
                    self.load_executors();
                }
                Err(error) => {
                    self.note_error(&error);
                    self.toast_error(format!("Could not move the session: {error}"));
                }
            }
        }
    }

    /// Draws the switcher dialog.
    pub fn executor_dialog(&mut self, ctx: &Context) {
        let colors = theme::colors(ctx);
        let mut open = true;
        let current = self.current_executor_target();
        let mut chosen: Option<ExecutorTarget> = None;
        let busy = self.executors.move_pending.is_some();

        Window::new("Run this session on")
            .open(&mut open)
            .resizable(false)
            .collapsible(false)
            .default_width(560.0)
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 96.0))
            .show(ctx, |ui| {
                components::hint(
                    ui,
                    "The session keeps its history wherever it runs. Moving it pushes the \
                     working copy first, so nothing committed is lost.",
                    &colors,
                );
                ui.add_space(space::P12);

                if self.executors.items.is_empty() {
                    components::hint(ui, "No executors reported yet.", &colors);
                }

                primitives::section_label(ui, "Executors", &colors);
                for info in &self.executors.items {
                    let target = info.target();
                    let selected = self.executors.selected == target;
                    let detail = executor_detail(info, target == current);
                    let response = ExecutorOption::new(&info.name, &detail, option_state(info))
                        .selected(selected)
                        .show(ui, &colors);
                    if response.clicked() && info.selectable() {
                        self.executors.selected = target;
                    }
                    ui.add_space(space::P4);
                }

                ui.add_space(space::P12);
                ui.horizontal(|ui| {
                    if ui.add(components::secondary_button("Cancel")).clicked() {
                        self.dialog = Dialog::None;
                    }
                    let selected = self.executors.selected;
                    let movable = selected != current
                        && self
                            .executors
                            .items
                            .iter()
                            .any(|info| info.target() == selected && info.selectable());
                    let label = match selected {
                        ExecutorTarget::Server => "Move to the server".to_owned(),
                        ExecutorTarget::Device(_) => self
                            .executors
                            .items
                            .iter()
                            .find(|info| info.target() == selected)
                            .map_or_else(
                                || "Move".to_owned(),
                                |info| format!("Move to {}", info.name),
                            ),
                    };
                    if ui
                        .add_enabled(movable && !busy, components::primary_button(label, &colors))
                        .clicked()
                    {
                        chosen = Some(selected);
                    }
                    if busy {
                        ui.spinner();
                    }
                });

                if let Some(progress) = self.session.handoff.clone() {
                    ui.add_space(space::P12);
                    ui.separator();
                    ui.add_space(space::P8);
                    handoff_card(ui, &progress, &colors);
                }
            });

        if !open {
            self.dialog = Dialog::None;
        }
        if let Some(target) = chosen {
            self.move_session_executor(target);
        }
    }

    /// Asks the server to move the open session.
    fn move_session_executor(&mut self, target: ExecutorTarget) {
        let Some(session) = self.selected_session else {
            return;
        };
        let api = self.api.clone();
        self.executors.move_pending =
            task::spawn(async move { api.set_session_executor(session, target).await });
        if self.executors.move_pending.is_none() {
            self.toast_error("Async runtime unavailable");
        }
    }
}

/// Draws the handoff steps, or the reason the move stopped.
pub fn handoff_card(
    ui: &mut egui::Ui,
    progress: &smutje_protocol::HandoffProgress,
    colors: &theme::Colors,
) {
    primitives::section_label(ui, "Handoff", colors);
    match &progress.state {
        HandoffState::Running { step } => {
            let steps: Vec<(&str, StepState)> = HandoffStep::all()
                .into_iter()
                .map(|candidate| {
                    let state = match candidate.order().cmp(&step.order()) {
                        std::cmp::Ordering::Less => StepState::Done,
                        std::cmp::Ordering::Equal => StepState::Current,
                        std::cmp::Ordering::Greater => StepState::Pending,
                    };
                    (candidate.label(), state)
                })
                .collect();
            ProgressSteps::new(&steps).show(ui, colors);
        }
        HandoffState::Done => {
            ui.label(RichText::new("Done.").small().color(colors.success));
        }
        HandoffState::Failed { reason } => {
            components::error_banner(ui, colors, reason);
        }
    }
    if let Some(warning) = &progress.warning {
        ui.add_space(space::P4);
        components::notice_banner(ui, colors, warning);
    }
}

/// The sub-line under an executor's name.
#[must_use]
pub fn executor_detail(info: &ExecutorInfo, is_current: bool) -> String {
    let mut parts = Vec::new();
    if is_current {
        parts.push("current".to_owned());
    }
    parts.push(platform_label(info.platform).to_owned());
    if !info.runtime.is_empty() {
        parts.push(info.runtime.join(", "));
    }
    if info.sessions > 0 {
        let word = if info.sessions == 1 {
            "session"
        } else {
            "sessions"
        };
        parts.push(format!("{} {word}", info.sessions));
    }
    if !info.capabilities.can_execute {
        parts.push("controller only".to_owned());
    }
    parts.join(" · ")
}

/// Maps the protocol state onto the component's.
#[must_use]
pub const fn option_state(info: &ExecutorInfo) -> OptionState {
    match info.state {
        ExecutorState::Online => {
            if info.capabilities.can_execute {
                OptionState::Online
            } else {
                // A controller is reachable but can never take the loop, so it
                // reads as unavailable rather than merely busy.
                OptionState::Offline
            }
        }
        ExecutorState::Busy => OptionState::Busy,
        ExecutorState::Offline => OptionState::Offline,
    }
}

const fn platform_label(platform: smutje_protocol::Platform) -> &'static str {
    use smutje_protocol::Platform;
    match platform {
        Platform::Linux => "Linux",
        Platform::Macos => "macOS",
        Platform::Windows => "Windows",
        Platform::Android => "Android",
        Platform::Ios => "iOS",
        Platform::Web => "Web",
        Platform::Server => "server",
        Platform::Unknown => "unknown",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use smutje_protocol::{DeviceCapabilities, Platform};

    fn info(state: ExecutorState, can_execute: bool) -> ExecutorInfo {
        let mut capabilities = DeviceCapabilities::desktop_executor();
        capabilities.can_execute = can_execute;
        ExecutorInfo {
            device_id: None,
            name: "desktop".to_owned(),
            platform: Platform::Macos,
            capabilities,
            state,
            last_seen_at: None,
            load: None,
            runtime: vec!["podman".to_owned()],
            sessions: 0,
        }
    }

    #[test]
    fn the_detail_line_names_the_platform_and_runtime() {
        let detail = executor_detail(&info(ExecutorState::Online, true), false);
        assert_eq!(detail, "macOS · podman");
    }

    #[test]
    fn the_current_executor_is_marked() {
        let detail = executor_detail(&info(ExecutorState::Online, true), true);
        assert!(detail.starts_with("current · "), "{detail}");
    }

    #[test]
    fn running_sessions_are_counted_with_the_right_word() {
        let mut one = info(ExecutorState::Busy, true);
        one.sessions = 1;
        assert!(executor_detail(&one, false).contains("1 session"));
        one.sessions = 3;
        assert!(executor_detail(&one, false).contains("3 sessions"));
    }

    #[test]
    fn a_controller_is_never_offered_as_available() {
        let controller = info(ExecutorState::Online, false);
        assert_eq!(option_state(&controller), OptionState::Offline);
        assert!(executor_detail(&controller, false).contains("controller only"));
    }

    #[test]
    fn states_map_one_to_one_for_real_executors() {
        assert_eq!(
            option_state(&info(ExecutorState::Online, true)),
            OptionState::Online
        );
        assert_eq!(
            option_state(&info(ExecutorState::Busy, true)),
            OptionState::Busy
        );
        assert_eq!(
            option_state(&info(ExecutorState::Offline, true)),
            OptionState::Offline
        );
    }
}
