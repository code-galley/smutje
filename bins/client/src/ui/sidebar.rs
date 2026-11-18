// SPDX-License-Identifier: AGPL-3.0-or-later
//! The projects and sessions sidebar (`docs/ui-design.md` §3 and §9.1).
//!
//! Two labelled sections of rows, the selected one on the raised ground, and a
//! dashed "+ New session" pinned to the bottom. Session rows carry a second
//! line saying where the session stands — "running on desktop", "waiting for
//! you", "done · yesterday" — with a dot that only repeats what the words say.

use egui::{Color32, Rect, RichText, Stroke, Ui, vec2};

use crate::theme::{self, Colors, radius, size, space};
use crate::ui::primitives::{self, StatusTone};

/// A project row.
#[derive(Debug, Clone, Copy)]
pub struct SidebarProject<'a> {
    /// Project name.
    pub name: &'a str,
    /// Drawn on the raised ground.
    pub selected: bool,
}

/// A session row.
#[derive(Debug, Clone, Copy)]
pub struct SidebarSession<'a> {
    /// Session title.
    pub title: &'a str,
    /// The second line, e.g. "running on desktop".
    pub state: &'a str,
    /// Tone of the leading dot; `None` draws no dot.
    pub tone: Option<StatusTone>,
    /// Drawn on the raised ground.
    pub selected: bool,
}

/// What the viewer did in the sidebar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SidebarAction {
    /// A project row, by index.
    SelectProject(usize),
    /// A session row, by index.
    SelectSession(usize),
    /// The "+" beside the PROJECTS label.
    NewProject,
    /// The dashed button at the bottom.
    NewSession,
}

/// The sidebar.
pub struct Sidebar<'a> {
    projects: &'a [SidebarProject<'a>],
    sessions: &'a [SidebarSession<'a>],
    projects_hint: &'a str,
    sessions_hint: &'a str,
    can_create_session: bool,
}

impl<'a> Sidebar<'a> {
    /// A sidebar over `projects` and `sessions`.
    #[must_use]
    pub const fn new(
        projects: &'a [SidebarProject<'a>],
        sessions: &'a [SidebarSession<'a>],
    ) -> Self {
        Self {
            projects,
            sessions,
            projects_hint: "No projects yet.",
            sessions_hint: "No sessions in this project.",
            can_create_session: true,
        }
    }

    /// What to say when a section is empty.
    #[must_use]
    pub const fn hints(mut self, projects: &'a str, sessions: &'a str) -> Self {
        self.projects_hint = projects;
        self.sessions_hint = sessions;
        self
    }

    /// Whether the new-session button is enabled; it needs a project.
    #[must_use]
    pub const fn can_create_session(mut self, can: bool) -> Self {
        self.can_create_session = can;
        self
    }

    /// Paints the sidebar and reports what the viewer did.
    pub fn show(self, ui: &mut Ui, colors: &Colors) -> Option<SidebarAction> {
        let mut action = None;

        ui.horizontal(|ui| {
            primitives::section_label(ui, "Projects", colors);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                // SESSION-09: the small class gives no minimum, so at phone
                // width the "+" is raised to the touch target. Its accessible
                // name is the word, never the glyph.
                let add = ui
                    .add(
                        egui::Button::new("+")
                            .small()
                            .min_size(primitives::touch_min_size(ui)),
                    )
                    .on_hover_text("New project");
                add.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, true, "New project")
                });
                if add.clicked() {
                    action = Some(SidebarAction::NewProject);
                }
            });
        });

        // The two lists share the space: projects take at most a third so a
        // long project list cannot push the sessions out of view.
        let projects_height = (ui.available_height() * 0.33).clamp(80.0, 240.0);
        egui::ScrollArea::vertical()
            .id_salt("sidebar-projects")
            .max_height(projects_height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if self.projects.is_empty() {
                    hint(ui, self.projects_hint, colors);
                }
                for (index, project) in self.projects.iter().enumerate() {
                    if row(ui, project.selected, colors, project.name, |ui| {
                        ui.add(
                            egui::Label::new(RichText::new(project.name).color(colors.text))
                                .truncate(),
                        );
                    }) {
                        action = Some(SidebarAction::SelectProject(index));
                    }
                }
            });

        ui.add_space(space::P24);
        primitives::section_label(ui, "Sessions", colors);

        // Leave room for the pinned button below.
        let sessions_height = (ui.available_height() - size::TOUCH_TARGET).max(80.0);
        egui::ScrollArea::vertical()
            .id_salt("sidebar-sessions")
            .max_height(sessions_height)
            .auto_shrink([false, false])
            .show(ui, |ui| {
                if self.sessions.is_empty() {
                    hint(ui, self.sessions_hint, colors);
                }
                for (index, session) in self.sessions.iter().enumerate() {
                    if row(ui, session.selected, colors, session.title, |ui| {
                        ui.add(
                            egui::Label::new(RichText::new(session.title).color(colors.text))
                                .truncate(),
                        );
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = space::P4;
                            if let Some(tone) = session.tone {
                                primitives::StatusDot::bare(tone).show(ui, colors);
                            }
                            ui.add(
                                egui::Label::new(
                                    RichText::new(session.state)
                                        .small()
                                        .color(colors.text_muted),
                                )
                                .truncate(),
                            );
                        });
                    }) {
                        action = Some(SidebarAction::SelectSession(index));
                    }
                }
            });

        ui.add_space(space::P8);
        if dashed_button(ui, "+ New session", self.can_create_session, colors) {
            action = Some(SidebarAction::NewSession);
        }

        action
    }
}

/// A full-width row that highlights on hover and sits raised when selected.
fn row(
    ui: &mut Ui,
    selected: bool,
    colors: &Colors,
    label: &str,
    add_contents: impl FnOnce(&mut Ui),
) -> bool {
    let width = ui.available_width().max(1.0);
    let height = if selected { 46.0 } else { 44.0 };
    let (rect, response) = ui.allocate_exact_size(vec2(width, height), egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, true, selected, label));
    let fill = if selected {
        colors.bg_raised
    } else if response.hovered() {
        colors.bg_muted
    } else {
        Color32::TRANSPARENT
    };
    ui.painter().rect_filled(rect, radius::CONTROL, fill);
    let mut child = ui.new_child(
        egui::UiBuilder::new()
            .max_rect(rect.shrink2(vec2(space::P8, space::P4)))
            .layout(egui::Layout::top_down(egui::Align::LEFT)),
    );
    child.spacing_mut().item_spacing.y = space::P4;
    add_contents(&mut child);
    if response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response.clicked()
}

/// A full-width button with a dashed outline.
///
/// egui frames have no dashed stroke, so the outline is four dashed lines
/// painted around the allocated rect.
fn dashed_button(ui: &mut Ui, label: &str, enabled: bool, colors: &Colors) -> bool {
    let width = ui.available_width().max(1.0);
    // §2.3's 36 px dashed row is the desktop's; on the phone it is one touch
    // target tall so a thumb can hit it (SESSION-09).
    let height = if theme::is_phone_width(ui.ctx()) {
        size::TOUCH_TARGET
    } else {
        36.0
    };
    let (rect, response) = ui.allocate_exact_size(
        vec2(width, height),
        if enabled {
            egui::Sense::click()
        } else {
            egui::Sense::hover()
        },
    );
    let ink = if !enabled {
        colors.text_faint
    } else if response.hovered() {
        colors.accent
    } else {
        colors.text
    };
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, label));
    let stroke = Stroke::new(
        1.0,
        if enabled {
            colors.border_strong
        } else {
            colors.border
        },
    );
    paint_dashed_rect(ui, rect, stroke);
    ui.painter().text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        label,
        egui::TextStyle::Button.resolve(ui.style()),
        ink,
    );
    if enabled && response.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    response.clicked()
}

fn paint_dashed_rect(ui: &Ui, rect: Rect, stroke: Stroke) {
    let painter = ui.painter();
    let corners = [
        (rect.left_top(), rect.right_top()),
        (rect.right_top(), rect.right_bottom()),
        (rect.right_bottom(), rect.left_bottom()),
        (rect.left_bottom(), rect.left_top()),
    ];
    for (from, to) in corners {
        painter.add(egui::Shape::dashed_line(&[from, to], stroke, 5.0, 4.0));
    }
}

fn hint(ui: &mut Ui, text: &str, colors: &Colors) {
    ui.label(RichText::new(text).small().color(colors.text_faint));
}

/// The second line of a session row, and the tone of its dot.
///
/// The words carry the state; the dot only repeats it (`docs/ui-design.md`
/// §1), so a row still reads correctly in greyscale.
#[must_use]
pub fn session_state_line(
    status: smutje_protocol::SessionStatus,
    executor: Option<&str>,
    when: &str,
) -> (String, Option<StatusTone>) {
    use smutje_protocol::SessionStatus;
    match status {
        SessionStatus::Active => (
            executor.map_or_else(
                || "running".to_owned(),
                |device| format!("running on {device}"),
            ),
            Some(StatusTone::Good),
        ),
        SessionStatus::WaitingForPermission => {
            ("waiting for you".to_owned(), Some(StatusTone::Waiting))
        }
        SessionStatus::Migrating => ("moving executor".to_owned(), Some(StatusTone::Waiting)),
        SessionStatus::Idle => (format!("idle · {when}"), None),
        SessionStatus::Archived => (format!("done · {when}"), None),
    }
}

/// Padding that makes the sidebar match the design's 232 px column.
pub fn frame(colors: &Colors) -> egui::Frame {
    egui::Frame::new()
        .fill(colors.bg_panel)
        .inner_margin(theme::margin_xy(space::P12, space::P16))
}

#[cfg(test)]
mod tests {
    use super::*;
    use smutje_protocol::SessionStatus;

    #[test]
    fn a_running_session_names_its_executor() {
        let (line, tone) = session_state_line(SessionStatus::Active, Some("desktop"), "14:02");
        assert_eq!(line, "running on desktop");
        assert_eq!(tone, Some(StatusTone::Good));
    }

    #[test]
    fn a_running_session_without_an_executor_still_reads() {
        let (line, _) = session_state_line(SessionStatus::Active, None, "14:02");
        assert_eq!(line, "running");
    }

    #[test]
    fn quiet_states_carry_a_time_and_no_dot() {
        let (line, tone) = session_state_line(SessionStatus::Archived, None, "yesterday");
        assert_eq!(line, "done · yesterday");
        assert_eq!(tone, None);
        let (line, tone) = session_state_line(SessionStatus::Idle, None, "14:02");
        assert_eq!(line, "idle · 14:02");
        assert_eq!(tone, None);
    }

    #[test]
    fn waiting_states_are_called_out() {
        let (line, tone) = session_state_line(SessionStatus::WaitingForPermission, None, "now");
        assert_eq!(line, "waiting for you");
        assert_eq!(tone, Some(StatusTone::Waiting));
    }
}
