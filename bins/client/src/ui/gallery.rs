// SPDX-License-Identifier: AGPL-3.0-or-later
//! A component gallery for visual checks (`docs/ui-design.md` §7).
//!
//! Every component in §3 is drawn here from fixtures, so a theme change or a
//! spacing change can be reviewed in one screen instead of by reproducing the
//! state that would show each widget in a real session. Reachable from the
//! command palette; it holds no application state of its own.

use egui::{RichText, Ui};
use smutje_protocol::PermissionDecision;

use crate::theme::{self, Colors, Role, Weight, space};
use crate::ui::{
    composer::Composer,
    executor_option::{ExecutorOption, ExecutorState},
    jj_log_item::{JjLogItem, JjNode},
    message::{self, AgentMessageHeader, UserMessageHeader},
    mode_toggle::{AgentMode, ModeToggle},
    permission_prompt::PermissionPrompt,
    primitives::{self, StatusDot, StatusTone},
    progress_steps::{ProgressSteps, StepState},
    shell_block::{self, ShellBlock},
    sidebar::{Sidebar, SidebarProject, SidebarSession},
    status_bar::{self, StatusBar, StatusItem},
    tabs::Tabs,
    task_card::TaskCard,
    thinking_block::ThinkingBlock,
    todo_list::{self, TodoItem, TodoList, TodoState},
    tool_card::{ToolCard, ToolCardBody, count_changes},
    tool_line::{self, ToolLine},
    top_bar::{Participant, TopBar, TopBarButton},
};

/// A sample patch, small enough to read and large enough to show both signs.
const SAMPLE_PATCH: &str = "@@ -12,7 +12,8 @@\n fn main() {\n-    println!(\"hi\");\n+    println!(\"ahoy\");\n+    sail();\n }\n";

/// A patch that exercises all five row kinds in one frame: a `diff --git`
/// line, a `---`/`+++` pair, an extended header, a hunk header, context, an
/// addition, a deletion and the no-newline marker. Its hunk counts are honest
/// (3 old lines, 4 new), so the marker is the row just after the hunk ends.
const MULTI_FILE_PATCH: &str = "diff --git a/src/sail.rs b/src/sail.rs\nnew file mode 100644\n--- /dev/null\n+++ b/src/sail.rs\n@@ -12,3 +12,4 @@\n fn main() {\n-    println!(\"hi\");\n+    println!(\"ahoy\");\n+    sail();\n }\n\\ No newline at end of file\n";

/// The glyphs the bundled faces must carry: letters, digits, an arrow, a
/// diamond and a tick. Rendered in every face so a wrong face is visible.
const WEIGHT_FIXTURE: &str = "Smutje sails 400/500/700 · → ◆ ✓";

/// One line of prose per role, long enough to show the size and the spacing.
const ROLE_FIXTURE: &str = "Smutje sails the code galley · → ◆ ✓";

/// The gallery's own interaction state.
#[derive(Debug, Default)]
pub struct Gallery {
    mode: AgentMode,
    tab: usize,
    composer_text: String,
    prompt_text: String,
}

impl Gallery {
    /// Draws the gallery.
    pub fn show(&mut self, ui: &mut Ui, colors: &Colors) {
        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.heading("Component gallery");
            ui.label(
                RichText::new("Fixtures for every component in docs/ui-design.md §3.")
                    .small()
                    .color(colors.text_muted),
            );
            // D-21: the first-frame probe line, so a browser observation can
            // quote it without opening a console. Absent in a bare test
            // context, where nothing has probed the fonts.
            if let Some(probe) = ui
                .ctx()
                .data(|data| data.get_temp::<String>(theme::probe_id()))
            {
                ui.label(
                    theme::type_scale(ui.ctx())
                        .text(Weight::Regular, Role::Meta)
                        .rich(probe)
                        .color(colors.text_muted),
                );
            }
            ui.add_space(space::P16);

            self.palette(ui, colors);
            self.spacing(ui, colors);
            self.typography(ui, colors);
            self.shell(ui, colors);
            self.chrome(ui, colors);
            self.conversation(ui, colors);
            self.diff(ui, colors);
            self.handoff(ui, colors);
        });
    }

    fn palette(&mut self, ui: &mut Ui, colors: &Colors) {
        group(ui, "Palette", colors, |ui| {
            ui.horizontal_wrapped(|ui| {
                for (name, color) in [
                    ("app", colors.bg_app),
                    ("panel", colors.bg_panel),
                    ("raised", colors.bg_raised),
                    ("terminal", colors.bg_terminal),
                    ("accent", colors.accent),
                    ("success", colors.success),
                    ("warning", colors.warning),
                    ("danger", colors.danger),
                    ("info", colors.info),
                ] {
                    swatch(ui, name, color, colors);
                }
            });
            ui.add_space(space::P8);
            let applied = theme::accent(ui.ctx());
            ui.label(
                RichText::new(format!("Accent: {}", applied.label()))
                    .small()
                    .color(colors.text_muted),
            );
            ui.horizontal_wrapped(|ui| {
                for swatch in theme::AccentSwatch::ALL {
                    let resolved = colors.with_accent(swatch, theme::is_dark(colors));
                    accent_pair(ui, swatch, &resolved, swatch == applied, colors);
                }
            });
            ui.add_space(space::P8);
            ui.horizontal_wrapped(|ui| {
                StatusDot::new(StatusTone::Good, "online").show(ui, colors);
                StatusDot::new(StatusTone::Waiting, "waiting for you").show(ui, colors);
                StatusDot::new(StatusTone::Bad, "failed").show(ui, colors);
                StatusDot::new(StatusTone::Idle, "offline").show(ui, colors);
                StatusDot::new(StatusTone::Agent, "agent").show(ui, colors);
            });
            ui.add_space(space::P8);
            ui.horizontal_wrapped(|ui| {
                for (index, name) in ["Ana Oliveira", "Jonas", "Mira Soto"].iter().enumerate() {
                    let (chip, _) = theme::presence(index);
                    primitives::Avatar::new(&message::initials(name), chip).show(ui, colors);
                }
                primitives::Avatar::agent(colors).show(ui, colors);
            });
        });
    }

    /// §2.3's spacing scale drawn at true width, plus the table's three
    /// remaining entries: the large and sheet radii and the phone button.
    ///
    /// The rows are the rungs' call sites until Phase 2's layout classes
    /// land, so a rung cannot ship declared-but-unused: the widths ascend
    /// visibly, `P2` sits next to `P4` where a wrong mapping would hide, and
    /// `every_spacing_rung_is_used` fails if a row is removed.
    fn spacing(&mut self, ui: &mut Ui, colors: &Colors) {
        group(ui, "Spacing", colors, |ui| {
            for (label, rung) in [
                ("P2", space::P2),
                ("P4", space::P4),
                ("P6", space::P6),
                ("P8", space::P8),
                ("P10", space::P10),
                ("P12", space::P12),
                ("P14", space::P14),
                ("P16", space::P16),
                ("P20", space::P20),
                ("P24", space::P24),
                ("P32", space::P32),
                ("P40", space::P40),
                ("P48", space::P48),
            ] {
                ui.horizontal(|ui| {
                    ui.add_sized(
                        egui::vec2(84.0, 16.0),
                        egui::Label::new(
                            RichText::new(format!("{label} · {rung:.0} pt"))
                                .small()
                                .color(colors.text_muted),
                        ),
                    );
                    let (bar, _) =
                        ui.allocate_exact_size(egui::vec2(rung, 10.0), egui::Sense::hover());
                    ui.painter()
                        .rect_filled(bar, theme::radius::CHIP, colors.accent_tint);
                    ui.painter().rect_stroke(
                        bar,
                        theme::radius::CHIP,
                        egui::Stroke::new(1.0, colors.border),
                        egui::StrokeKind::Inside,
                    );
                });
            }

            ui.add_space(space::P16);
            ui.horizontal_wrapped(|ui| {
                large_radius_sample(ui, colors);
                sheet_radius_sample(ui, colors);
                phone_button_sample(ui, colors);
            });
        });
    }

    fn typography(&mut self, ui: &mut Ui, colors: &Colors) {
        let scale = theme::type_scale(ui.ctx());
        group(ui, "Type", colors, |ui| {
            // The weight axis: one fixture, four faces, one body size.
            for weight in [Weight::Regular, Weight::Medium, Weight::Bold] {
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{} {weight:?}", weight.points()))
                            .small()
                            .color(colors.text_muted),
                    );
                    ui.label(
                        scale
                            .text(weight, Role::Body)
                            .rich(WEIGHT_FIXTURE)
                            .color(colors.text),
                    );
                });
            }
            ui.horizontal(|ui| {
                ui.label(RichText::new("italic").small().color(colors.text_muted));
                ui.label(
                    scale
                        .italic(Role::Body)
                        .rich(WEIGHT_FIXTURE)
                        .color(colors.text),
                );
            });

            ui.add_space(space::P8);

            // The role ramp: every role, its name and the point size it
            // resolved to on the current scale.
            for role in Role::ALL {
                let text = scale.text(Weight::Regular, role);
                let size = text.font_id().size;
                ui.horizontal(|ui| {
                    ui.label(
                        RichText::new(format!("{role:?}").to_lowercase())
                            .small()
                            .color(colors.text_muted),
                    );
                    ui.label(
                        RichText::new(format!("{size:.0}"))
                            .small()
                            .color(colors.text_muted),
                    );
                    ui.label(text.rich(ROLE_FIXTURE).color(colors.text));
                });
            }

            ui.add_space(space::P8);

            // The two tokens every later screen uses, side by side, so the
            // weight difference is visible where it matters.
            ui.horizontal(|ui| {
                ui.label(
                    scale
                        .text(Weight::Medium, Role::Label)
                        .rich("PROJECTS")
                        .color(colors.text_muted),
                );
                ui.label(
                    scale
                        .text(Weight::Bold, Role::Wordmark)
                        .rich("smutje")
                        .color(colors.text),
                );
            });
        });
    }

    fn shell(&mut self, ui: &mut Ui, colors: &Colors) {
        group(ui, "Top bar", colors, |ui| {
            TopBar::new(&["code-galley", "smutje", "Fix sync push retries"])
                .participants(&[
                    Participant {
                        initials: "JK",
                        label: "Jonas",
                        slot: 0,
                        is_agent: false,
                    },
                    Participant {
                        initials: "AM",
                        label: "Ana",
                        slot: 1,
                        is_agent: false,
                    },
                    Participant {
                        initials: "S",
                        label: "Smutje, the agent",
                        slot: 0,
                        is_agent: true,
                    },
                ])
                .buttons(&[TopBarButton {
                    label: "TERM",
                    hint: "Toggle the terminal panel",
                    active: true,
                }])
                .share(true)
                .show(ui, colors);
            ui.add_space(space::P8);
            // The narrow variant: wordmark and breadcrumb both collapse.
            TopBar::new(&["code-galley", "smutje", "Fix sync push retries"])
                .compact(true)
                .show(ui, colors);
        });

        group(ui, "Status bar", colors, |ui| {
            let connected = status_bar::connected_label(3).unwrap_or_default();
            let model = status_bar::agent_and_model("build", "anthropic/sonnet");
            let usage = status_bar::usage_label("12.4k", "$0.21");
            StatusBar::new(
                &[StatusItem::new(&connected), StatusItem::new(&model)],
                &[
                    StatusItem::new("rust-analyzer ok"),
                    StatusItem::new(&usage),
                    StatusItem::toned("jj synced", StatusTone::Good),
                ],
            )
            .executor(StatusTone::Good, "desktop · executor")
            .show(ui, colors);
            ui.add_space(space::P8);
            // The editor variant carries different facts, not a different bar.
            StatusBar::new(
                &[
                    StatusItem::new("ln 41, col 12"),
                    StatusItem::new("rust"),
                    StatusItem::new("NORMAL"),
                ],
                &[
                    StatusItem::toned("2 warnings", StatusTone::Waiting),
                    StatusItem::new("2 editing · CRDT live"),
                ],
            )
            .show(ui, colors);
        });

        group(ui, "Sidebar", colors, |ui| {
            // A fixed height so the pinned button has something to pin to.
            ui.allocate_ui(egui::vec2(theme::size::SIDEBAR, 320.0), |ui| {
                Sidebar::new(
                    &[
                        SidebarProject {
                            name: "smutje",
                            selected: true,
                        },
                        SidebarProject {
                            name: "website",
                            selected: false,
                        },
                    ],
                    &[
                        SidebarSession {
                            title: "Fix sync push retries",
                            state: "running on desktop",
                            tone: Some(StatusTone::Good),
                            selected: true,
                        },
                        SidebarSession {
                            title: "Add LSP rename tool",
                            state: "waiting for you",
                            tone: Some(StatusTone::Waiting),
                            selected: false,
                        },
                        SidebarSession {
                            title: "Flaky handoff test",
                            state: "done · yesterday",
                            tone: None,
                            selected: false,
                        },
                    ],
                )
                .show(ui, colors);
            });
        });
    }

    fn chrome(&mut self, ui: &mut Ui, colors: &Colors) {
        group(ui, "Chrome", colors, |ui| {
            ui.horizontal_wrapped(|ui| {
                if let Some(mode) = ModeToggle::new(self.mode).show(ui, colors) {
                    self.mode = mode;
                }
                primitives::pill(ui, StatusTone::Good, "desktop · executor", colors);
                primitives::keycap(ui, "Ctrl K", colors);
                primitives::tag_chip(ui, "bash · sandbox", colors);
            });
            ui.add_space(space::P8);
            if let Some(tab) =
                Tabs::new(&["Files", "Diff", "jj log", "Todo"], self.tab).show(ui, colors)
            {
                self.tab = tab;
            }
            ui.add_space(space::P8);
            JjLogItem::new(
                JjNode::WorkingCopy,
                "kxqzrv",
                "Phase 8: debugger scaffolding",
            )
            .meta("turn 6")
            .undo(true)
            .show(ui, colors);
            JjLogItem::new(JjNode::Bookmark, "main", "Phase 7: editor and terminal")
                .show(ui, colors);
            JjLogItem::new(JjNode::Change, "ouwmls", "Polish client spacing").show(ui, colors);
        });
    }

    fn conversation(&mut self, ui: &mut Ui, colors: &Colors) {
        group(ui, "Conversation", colors, |ui| {
            message::user_block(ui, colors, |ui| {
                UserMessageHeader::new("Jonas", "14:02")
                    .origin("from phone")
                    .presence_slot(1)
                    .show(ui, colors);
                ui.label(
                    RichText::new("Make the greeting nautical and add a sail() call.")
                        .color(colors.text),
                );
            });
            ui.add_space(space::P8);

            ui.horizontal(|ui| {
                message::agent_avatar(ui, colors);
                AgentMessageHeader::new("build", "claude-opus-5", "14:02").show(ui, colors);
            });
            ThinkingBlock::new("The greeting lives in main.rs; sail() needs a stub.")
                .seconds(6.0)
                .default_open(true)
                .show(ui, colors);
            ToolLine::new("Read", "src/main.rs").show(ui, colors);
            ToolLine::new("Grep", "\"println\"")
                .detail(&tool_line::grep_detail(4, 2))
                .show(ui, colors);
            ToolLine::new("Glob", "**/*.toml")
                .detail(&tool_line::glob_detail(0))
                .show(ui, colors);
            ToolLine::new("Bash", "cargo deny check")
                .detail("exit 101")
                .failed(true)
                .show(ui, colors);
            ui.add_space(space::P8);

            TaskCard::new(
                "Audit the greeting call sites",
                "general",
                3,
                "Only main.rs prints a greeting; nothing else needs changing.",
            )
            .show(ui, colors);
            ui.add_space(space::P8);

            ToolCard::new("edit", "src/main.rs")
                .counts(count_changes(SAMPLE_PATCH).0, count_changes(SAMPLE_PATCH).1)
                .action("Open in editor")
                .footer("rust-analyzer: no errors")
                .body(ToolCardBody::Diff {
                    patch: SAMPLE_PATCH,
                    compact: true,
                })
                .show(ui, colors);
            ui.add_space(space::P8);

            ToolCard::new("read", "crates/debug/src/lib.rs")
                .action("Open in editor")
                .body(ToolCardBody::Text(
                    "//! Debug Adapter Protocol client.\n#![forbid(unsafe_code)]",
                ))
                .show(ui, colors);
            ui.add_space(space::P8);

            ShellBlock::new(
                "cargo test -p smutje-client",
                "running 2 tests\ntest result: ok",
            )
            .meta(&shell_block::sandbox_meta(true, 4.13))
            .ok(true)
            .show(ui, colors);
            ui.add_space(space::P8);

            let todos = [
                TodoItem::new("Read the greeting call sites", TodoState::Done),
                TodoItem::new("Write the sail() stub", TodoState::InProgress),
                TodoItem::new("Run the test suite", TodoState::Pending),
            ];
            TodoList::new(&todos).show(ui, colors);
            ui.label(
                RichText::new(todo_list::todo_progress(&todos))
                    .small()
                    .color(colors.text_muted),
            );
            ui.add_space(space::P8);

            PermissionPrompt::new(
                "Smutje wants network access",
                "crates.io is needed to add the `nautical` crate to Cargo.toml.",
            )
            .tool("bash")
            .choices(&[
                PermissionDecision::AllowOnce,
                PermissionDecision::AllowSession,
                PermissionDecision::DenyOnce,
            ])
            .show(ui, colors);
            ui.add_space(space::P4);
            PermissionPrompt::new(
                "Smutje wants to run `rm -rf target`",
                "Freeing disk space before the release build.",
            )
            .compact(true)
            .answered(Some("Ana"), PermissionDecision::DenyOnce)
            .show(ui, colors);
            ui.add_space(space::P8);

            message::live_status(ui, "Writing docs/decisions.md…", 0.3, colors);
            ui.add_space(space::P8);

            let queued = [crate::ui::composer::queued_line(
                "Ana",
                None,
                "also update the README",
            )];
            Composer::new(&mut self.composer_text, "build", "claude-opus-5")
                .queued(&queued)
                .show(ui, colors);
            ui.add_space(space::P12);
            Composer::new(&mut self.prompt_text, "build", "claude-opus-5")
                .prompt_style(true)
                .enabled(!self.composer_text.is_empty())
                .show(ui, colors);
        });
    }

    /// The diff module's painting surface (§3's tool-card body and §4.8's
    /// review rows).
    ///
    /// Every row kind appears at least once, in both densities, next to the
    /// header arithmetic that describes the same rows.
    fn diff(&mut self, ui: &mut Ui, colors: &Colors) {
        group(ui, "Diff", colors, |ui| {
            crate::ui::diff::show_patch(ui, SAMPLE_PATCH, false, colors);

            ui.add_space(space::P12);
            ui.label(RichText::new("full").small().color(colors.text_muted));
            crate::ui::diff::show_patch(ui, MULTI_FILE_PATCH, false, colors);

            ui.add_space(space::P8);
            ui.label(RichText::new("compact").small().color(colors.text_muted));
            crate::ui::diff::show_patch(ui, MULTI_FILE_PATCH, true, colors);

            ui.add_space(space::P12);
            ui.label(RichText::new("counts").small().color(colors.text_muted));
            primitives::diff_counts(ui, 4, 1, colors);
        });
    }

    fn handoff(&mut self, ui: &mut Ui, colors: &Colors) {
        group(ui, "Handoff", colors, |ui| {
            ExecutorOption::new(
                "Server",
                "always on · podman sandbox",
                ExecutorState::Online,
            )
            .selected(true)
            .show(ui, colors);
            ui.add_space(space::P4);
            ExecutorOption::new("This desktop", "macOS · local sandbox", ExecutorState::Busy)
                .show(ui, colors);
            ui.add_space(space::P4);
            ExecutorOption::new("Laptop", "last seen yesterday", ExecutorState::Offline)
                .show(ui, colors);
            ui.add_space(space::P12);
            ProgressSteps::new(&[
                ("Paused after current step", StepState::Done),
                ("jj snapshot pushed", StepState::Done),
                ("Server pulling changes", StepState::Current),
                ("Starting sandbox, LSP, MCP", StepState::Pending),
                ("Session resumes", StepState::Pending),
            ])
            .show(ui, colors);
        });
    }
}

fn group(ui: &mut Ui, title: &str, colors: &Colors, add_contents: impl FnOnce(&mut Ui)) {
    primitives::section_label(ui, title, colors);
    primitives::card(colors).show(ui, |ui| {
        ui.set_width(ui.available_width());
        add_contents(ui);
    });
    ui.add_space(space::P16);
}

fn swatch(ui: &mut Ui, name: &str, color: egui::Color32, colors: &Colors) {
    ui.vertical(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(56.0, 28.0), egui::Sense::hover());
        ui.painter().rect_filled(rect, theme::radius::CHIP, color);
        ui.painter().rect_stroke(
            rect,
            theme::radius::CHIP,
            egui::Stroke::new(1.0, colors.border),
            egui::StrokeKind::Inside,
        );
        ui.label(RichText::new(name).small().color(colors.text_muted));
    });
}

/// One accent swatch for the palette row: the solid chip carrying its
/// `accent_on` sample, the `accent_tint` block carrying its label ink, and
/// the swatch name. The applied swatch is the only one with the strong
/// border; the row is read-only in this phase (Phase 6 owns the control).
fn accent_pair(
    ui: &mut Ui,
    swatch: theme::AccentSwatch,
    resolved: &Colors,
    current: bool,
    colors: &Colors,
) {
    ui.vertical(|ui| {
        let (chip, _) = ui.allocate_exact_size(egui::vec2(56.0, 28.0), egui::Sense::hover());
        ui.painter()
            .rect_filled(chip, theme::radius::CHIP, resolved.accent);
        ui.painter().rect_stroke(
            chip,
            theme::radius::CHIP,
            egui::Stroke::new(
                1.0,
                if current {
                    colors.border_strong
                } else {
                    colors.border
                },
            ),
            egui::StrokeKind::Inside,
        );
        ui.put(
            chip.shrink(2.0),
            egui::Label::new(RichText::new("Aa").small().color(resolved.accent_on)),
        );

        let (tint, _) = ui.allocate_exact_size(egui::vec2(56.0, 22.0), egui::Sense::hover());
        ui.painter()
            .rect_filled(tint, theme::radius::CHIP, resolved.accent_tint);
        ui.put(
            tint.shrink(2.0),
            egui::Label::new(RichText::new("Aa").small().color(resolved.accent_tint_text)),
        );

        ui.label(RichText::new(swatch.label()).small().color(if current {
            colors.text
        } else {
            colors.text_muted
        }));
    });
}

/// A card drawn at `radius::LARGE` — §2.3's large-container corner.
///
/// The gallery is the only call site D-20 needs: the constant is part of the
/// closed table, and drawing it once proves the radius rather than leaving an
/// unused `pub const` behind a `dead_code` allow.
fn large_radius_sample(ui: &mut Ui, colors: &Colors) {
    ui.vertical(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(148.0, 56.0), egui::Sense::hover());
        ui.painter()
            .rect_filled(rect, theme::radius::LARGE, colors.bg_raised);
        ui.painter().rect_stroke(
            rect,
            theme::radius::LARGE,
            egui::Stroke::new(1.0, colors.border),
            egui::StrokeKind::Inside,
        );
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            format!("LARGE · {}", theme::radius::LARGE),
            theme::type_scale(ui.ctx())
                .text(Weight::Regular, Role::Body)
                .font_id(),
            colors.text_muted,
        );
        ui.label(
            RichText::new("large container")
                .small()
                .color(colors.text_muted),
        );
    });
}

/// A bottom sheet drawn at `radius::SHEET` — top corners only, as §2.3's
/// sheet sits on the bottom edge of the window.
fn sheet_radius_sample(ui: &mut Ui, colors: &Colors) {
    ui.vertical(|ui| {
        let (rect, _) = ui.allocate_exact_size(egui::vec2(148.0, 56.0), egui::Sense::hover());
        let corners = egui::CornerRadius {
            nw: theme::radius::SHEET,
            ne: theme::radius::SHEET,
            sw: 0,
            se: 0,
        };
        ui.painter().rect_filled(rect, corners, colors.bg_raised);
        ui.painter().rect_stroke(
            rect,
            corners,
            egui::Stroke::new(1.0, colors.border),
            egui::StrokeKind::Inside,
        );
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            format!("SHEET · {}", theme::radius::SHEET),
            theme::type_scale(ui.ctx())
                .text(Weight::Regular, Role::Body)
                .font_id(),
            colors.text_muted,
        );
        ui.label(
            RichText::new("bottom sheet")
                .small()
                .color(colors.text_muted),
        );
    });
}

/// The phone primary button at `size::PHONE_BUTTON`, in the permission
/// prompt's accent-filled shape (§2.3's 48–52 px range).
fn phone_button_sample(ui: &mut Ui, colors: &Colors) {
    ui.vertical(|ui| {
        let (rect, _) = ui.allocate_exact_size(
            egui::vec2(148.0, theme::size::PHONE_BUTTON),
            egui::Sense::hover(),
        );
        ui.painter()
            .rect_filled(rect, theme::radius::CONTROL, colors.accent);
        ui.painter().text(
            rect.center(),
            egui::Align2::CENTER_CENTER,
            "Allow once",
            theme::type_scale(ui.ctx())
                .text(Weight::Medium, Role::Body)
                .font_id(),
            colors.accent_on,
        );
        ui.label(
            RichText::new(format!("PHONE_BUTTON · {:.0}", theme::size::PHONE_BUTTON))
                .small()
                .color(colors.text_muted),
        );
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Runs the gallery through two real egui frames at a given size.
    ///
    /// There is no renderer here, so the texture deltas egui produces for its
    /// font atlas have to be dropped explicitly; epaint panics otherwise.
    fn lay_out(width: f32, height: f32, palette: &Colors) {
        let ctx = egui::Context::default();
        // The gallery paints the bundled faces by name, so the test installs the
        // same definitions the client installs at startup; without them every
        // named family is missing and the weight ladder cannot be laid out.
        ctx.set_fonts(theme::font_definitions());
        let mut gallery = Gallery::default();
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(width, height),
            )),
            ..Default::default()
        };
        // Two frames: the first allocates ids and sizes, the second runs with
        // the scroll area and collapsing headers already sized.
        for _ in 0..2 {
            let mut output = ctx.run_ui(input.clone(), |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    gallery.show(ui, palette);
                });
            });
            output.textures_delta.clear();
        }
    }

    /// The gallery draws every component and every builder variant, so this is
    /// the layout smoke test for the whole widget set: a panic, a duplicate
    /// id, or a negative size in any of them fails here instead of in a
    /// running client.
    #[test]
    fn the_gallery_lays_out_in_both_themes() {
        for palette in [theme::dark(), theme::light()] {
            lay_out(1280.0, 900.0, &palette);
        }
    }

    /// The same check at phone width, where every row has to wrap.
    #[test]
    fn the_gallery_lays_out_at_phone_width() {
        lay_out(390.0, 844.0, &theme::dark());
    }

    /// The phase's actual gate: the design's two reference widths in both
    /// themes.
    ///
    /// §4 names 1440×900 for desktop and 390×844 for phone, and success
    /// criterion 5 is a both-themes, two-width gallery pass. The two cases
    /// above predate that criterion and cover 1280 desktop plus dark phone
    /// only, so a light-theme regression at phone width would pass them. This
    /// test is additive: the old coverage is kept, not traded for the new.
    #[test]
    fn the_gallery_lays_out_at_every_target_width() {
        for (width, height, theme_name, palette) in [
            (1440.0, 900.0, "dark", theme::dark()),
            (1440.0, 900.0, "light", theme::light()),
            (390.0, 844.0, "dark", theme::dark()),
            (390.0, 844.0, "light", theme::light()),
        ] {
            lay_out_named(width, height, theme_name, palette);
        }
    }

    /// The diff painters run, in one module, and every row kind reaches the
    /// frame.
    ///
    /// The 6000 px viewport is the mechanism, not a preference: `Gallery::show`
    /// wraps every group in a `ScrollArea`, which clips its content `Ui`, and
    /// `egui::Label` paints only when `ui.is_rect_visible`. At 900 px only the
    /// first groups emit text, and the Diff group sits below the fold, so the
    /// assertions would find nothing.
    ///
    /// Two caveats. This capture proves the diff **painters** ran, not that the
    /// gallery's proportions read correctly — shell fidelity is out of scope at
    /// 6000 px. And the design-size layout check is plan 10's
    /// `the_gallery_lays_out_at_the_design_sizes`, not this test. Do not tidy
    /// the height back to 900.
    #[test]
    fn diff_paints_from_one_module() {
        let capture = crate::ui::test_harness::Harness::render_with(
            egui::vec2(1440.0, 6000.0),
            theme::ThemeChoice::Dark,
            |ui| {
                egui::CentralPanel::default().show(ui, |ui| {
                    Gallery::default().show(ui, &theme::colors(ui.ctx()));
                });
            },
        );
        capture.assert_drew(
            "diff paints from one module",
            1,
            &[
                "@@ -12,7 +12,8 @@",
                "sail();",
                "+4",
                "−1",
                "\\ No newline at end of file",
            ],
        );
    }

    /// Every component group's title reaches the frame after the plan-09 move.
    ///
    /// The 6000 px viewport is the mechanism, not a preference: `Gallery::show`
    /// wraps every group in a `ScrollArea`, a clipped `Label` paints no text,
    /// and `HANDOFF` is the last group — at 900 px it is off-screen and this
    /// assertion would prove nothing. The explicit `40` is the same minimum plan
    /// 10 uses: a frame that painted three strings could satisfy the three
    /// signatures and still be a blank gallery.
    ///
    /// This is a **content** check, not a layout check. It proves the groups
    /// paint at all, not that their proportions read correctly at 6000 px;
    /// shell fidelity is plan 10's `the_gallery_lays_out_at_the_design_sizes`.
    /// `hint` is deliberately absent here: the gallery has no `hint` call — its
    /// components are all `ui/` ones — so that helper's coverage is plan 09's
    /// welcome-route backstop, which is where it actually paints.
    #[test]
    fn the_gallery_still_draws_its_component_groups() {
        for (theme_choice, case) in [
            (theme::ThemeChoice::Dark, "gallery 1440×6000 dark"),
            (theme::ThemeChoice::Light, "gallery 1440×6000 light"),
        ] {
            let capture = crate::ui::test_harness::Harness::render_gallery(
                egui::vec2(1440.0, 6000.0),
                theme_choice,
            );
            capture.assert_drew(case, 40, &["PALETTE", "CONVERSATION", "HANDOFF"]);
        }
    }

    /// The phase's content gate: every §3 group paints in both themes.
    ///
    /// The 6000 px viewport is the mechanism, not a preference. `Gallery::show`
    /// wraps every group in a `ScrollArea`; a clipped `Label` paints nothing, so
    /// a 900 px capture holds only the first viewport's text. At 6000 px the
    /// whole tree is on screen, which is also why this is the only pass whose
    /// tree carries every group's nodes — hence the label assertion here rather
    /// than beside the design-size test.
    ///
    /// `group()` paints through `primitives::section_label`, which uppercases,
    /// so a lower-case title can never match and every signature below is the
    /// painted form.
    #[test]
    fn the_gallery_draws_every_component_in_both_themes() {
        let signatures = [
            "Component gallery",
            "PALETTE",
            "SPACING",
            "TYPE",
            "TOP BAR",
            "STATUS BAR",
            "SIDEBAR",
            "CHROME",
            "CONVERSATION",
            "DIFF",
            "HANDOFF",
        ];
        for (theme_choice, case) in [
            (theme::ThemeChoice::Dark, "gallery 1440×6000 dark"),
            (theme::ThemeChoice::Light, "gallery 1440×6000 light"),
        ] {
            let capture = crate::ui::test_harness::Harness::render_with(
                egui::vec2(1440.0, 6000.0),
                theme_choice,
                |ui| {
                    egui::CentralPanel::default().show(ui, |ui| {
                        let colors = crate::theme::colors(ui.ctx());
                        Gallery::default().show(ui, &colors);
                    });
                },
            );
            capture.assert_drew(case, 40, &signatures);
            // T-02-20: a component that lost its `widget_info` in the move to
            // `ui/` shows up here, in the one capture that holds every group.
            capture.assert_controls_are_labelled(case);
        }
    }

    /// The layout gate at the design's two reference sizes (§4).
    ///
    /// No group-title signatures here, deliberately: the `ScrollArea` clips at
    /// 900 px and at 844 px, so a below-fold string would fail on a correct
    /// tree. This test is the no-panic and above-fold check; the tall capture in
    /// `the_gallery_draws_every_component_in_both_themes` is the content sweep.
    #[test]
    fn the_gallery_lays_out_at_the_design_sizes() {
        for (width, height, theme_name, theme_choice) in [
            (1440.0, 900.0, "dark", theme::ThemeChoice::Dark),
            (1440.0, 900.0, "light", theme::ThemeChoice::Light),
            (390.0, 844.0, "dark", theme::ThemeChoice::Dark),
            (390.0, 844.0, "light", theme::ThemeChoice::Light),
        ] {
            let case = format!("gallery {width:.0}×{height:.0} {theme_name}");
            let capture = crate::ui::test_harness::Harness::render_gallery(
                egui::vec2(width, height),
                theme_choice,
            );
            capture.assert_drew(&case, 1, &["Component gallery"]);
        }
    }

    /// Lays one case out and names the width and theme if it panics.
    ///
    /// The gallery draws every component in one pass, so an overflow surfaces
    /// as whichever component panicked, without saying which of the four cases
    /// hit it. Catching the panic here turns "index out of bounds" into
    /// "gallery did not lay out at light 390×844: index out of bounds".
    fn lay_out_named(width: f32, height: f32, theme_name: &str, palette: Colors) {
        let case = format!("{theme_name} {width:.0}×{height:.0}");
        let laid_out = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            lay_out(width, height, &palette);
        }));
        if let Err(payload) = laid_out {
            panic!(
                "gallery did not lay out at {case}: {}",
                panic_message(payload.as_ref())
            );
        }
    }

    /// The message a caught panic carried.
    fn panic_message(payload: &(dyn std::any::Any + Send)) -> &str {
        if let Some(message) = payload.downcast_ref::<&str>() {
            message
        } else if let Some(message) = payload.downcast_ref::<String>() {
            message
        } else {
            "non-string panic payload"
        }
    }
}
