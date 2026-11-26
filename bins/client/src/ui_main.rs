// SPDX-License-Identifier: AGPL-3.0-or-later
//! Main shell: top bar, status bar, sidebar, project overview, dialogs, palette.

use egui::{
    Align, CentralPanel, ComboBox, Context, Frame, Label, Layout, Panel, RichText, ScrollArea,
    TextEdit, TextStyle, Ui, Window,
};
use smutje_protocol::{
    CreateProjectRequest, CreateSessionRequest, EditorSeverity, Project, ProjectId, SessionId,
};

use crate::{
    app::{ClientApp, FocusTarget},
    editor_util,
    reducer::short_time,
    router::{LayoutClass, Screen},
    state::{
        BottomTab, ConnectionState, ContextTab, Dialog, EditorTabState, MobileTab, NewProjectForm,
        NewSessionForm,
    },
    task, theme,
    theme::{Colors, size, space},
    ui::{
        primitives::{self, StatusTone, error_banner, hint, primary_button, secondary_button},
        sidebar, status_bar, text, top_bar,
    },
};

impl ClientApp {
    /// Draws the authenticated shell.
    ///
    /// The layout class is the only thing that decides which panels are
    /// mounted (D-29). It is derived from `ctx.viewport_rect().width()` — the
    /// window, never `ui.available_width()`, which is already inset by the
    /// panels mounted so far — so 599/600 and 899/900 are the only width facts
    /// the shell knows (D-28).
    pub fn main_ui(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let colors = theme::colors(&ctx);
        let layout = LayoutClass::from_width(ctx.viewport_rect().width());
        let compact = layout != LayoutClass::Desktop;
        // D-24: a full-screen destination replaces the whole body, and focus
        // mode is one. Its surrounding shell panels are dropped for that route
        // — and so is every control that would fire a flag for a panel the
        // route does not mount (`top_bar_buttons`, the phone tab bar and the
        // compact context strip each read the route for the same reason).
        // `the_focus_column_is_clamped_and_centred` fails if the left panel
        // survives, because the column's centre would move by its width.
        let full_screen = self.router.screen() == Screen::AgentChat;

        // First frame only. eframe writes the whole egui `Memory` to disk every
        // 30 s and reloads it, so a `PanelState` from an earlier run — or from
        // another class, since the class is part of the id — would otherwise
        // outlive the process. `Panel::outer_size` prefers a stored state over
        // `default_size` (`panel.rs:1115-1125`), so without this eviction the
        // `Persisted` geometry would never apply on a machine that had ever
        // dragged a panel and the field would look dead (research Pitfall 9).
        if !self.panels_seeded {
            self.evict_panel_states(ui);
            self.seed_open_flags(layout);
            self.panels_seeded = true;
        }

        Panel::top("smutje-top")
            .exact_size(size::TOP_BAR)
            .frame(chrome_frame(&colors, layout == LayoutClass::Phone))
            .show(ui, |ui| self.top_bar(ui, layout));

        if layout == LayoutClass::Phone {
            if !full_screen {
                // The tab bar chooses between the session's panels. Focus mode
                // mounts none of them and its way back is the breadcrumb (D-25),
                // so the bar is dropped rather than left selecting nothing.
                Panel::bottom("smutje-mobile-tabs")
                    // One touch target plus the inset that clears the home
                    // indicator.
                    .exact_size(size::TOUCH_TARGET + space::P24)
                    .frame(mobile_tab_frame(&colors))
                    .show(ui, |ui| self.mobile_tabs(ui));
            }
            Panel::bottom("smutje-status")
                // §2.3's 30 px status bar is the desktop's; the phone's carries
                // the executor pill, and a 30 px bar cannot host a 44 px
                // control (SESSION-09).
                .exact_size(size::TOUCH_TARGET)
                .frame(status_frame(&colors, true))
                .show(ui, |ui| self.status_bar(ui, true));

            CentralPanel::default_margins()
                .frame(
                    Frame::new()
                        .fill(colors.bg_app)
                        .inner_margin(theme::margin(space::P8)),
                )
                .show(ui, |ui| {
                    // A full-screen destination replaces the body on Phone too.
                    // The tab bar chooses between the session's panels; it must
                    // never suppress a route, or tapping SET from the Files tab
                    // would paint the breadcrumb for Settings over a file tree.
                    if self.router.screen() != Screen::Session {
                        self.central(ui);
                        return;
                    }
                    match self.mobile_tab {
                        MobileTab::Sessions => self.sidebar(ui),
                        MobileTab::Chat => self.central(ui),
                        MobileTab::Files => self.files_panel(ui),
                        MobileTab::Editor => self.editor_panel(ui),
                        MobileTab::Terminal => self.terminal_panel(ui),
                        MobileTab::Diff => self.diff_panel(ui),
                        MobileTab::Sync => self.sync_panel(ui),
                    }
                });
            return;
        }

        Panel::bottom("smutje-status")
            .exact_size(size::STATUS_BAR)
            .frame(status_frame(&colors, false))
            .show(ui, |ui| self.status_bar(ui, false));

        // Identical in both classes: Compact drops exactly one thing, which is
        // the context panel inlined into the row (D-29).
        // Focus mode owns the whole body (D-24), so none of the three mounts
        // below run for it — see `full_screen`.
        if self.left_open && !full_screen {
            Panel::left("smutje-left")
                .default_size(size::SIDEBAR)
                .size_range(190.0..=380.0)
                .resizable(true)
                .frame(sidebar::frame(&colors))
                .show(ui, |ui| self.sidebar(ui));
        }
        if !compact && self.right_open && !full_screen {
            // The size comes from `Persisted` for the class in force. `Panel`
            // still keeps its own `PanelState` per run; `Persisted` is the
            // truth across restarts and the class is part of the id salt, so
            // one width never decides another class's geometry (SESSION-08).
            let stored = self.persisted.panels(layout).right;
            let size_range = 300.0..=760.0;
            let panel_id = ui.scope_id().with(right_panel_salt(layout));
            let response = Panel::right(right_panel_salt(layout))
                .default_size(stored)
                .size_range(size_range.clone())
                .resizable(true)
                .frame(side_panel_frame(&colors))
                .show(ui, |ui| self.context_panel(ui, false));
            // `Panel::show` hands back the body's response, not its resize
            // handle's, so the gate reads the handle from the context by the
            // same salt the panel mounted with.
            let resized = Self::panel_is_being_resized(&ctx, panel_id);
            self.write_back_panel_size(
                layout,
                response.response.rect.width(),
                stored,
                resized,
                size_range,
                |prefs, size| prefs.right = size,
            );
        }
        // The terminal panel keeps its size and its `TERM` button at Compact:
        // dropping it there would leave the button toggling nothing. Only Phone
        // drops it, because the mobile tab bar already offers `Terminal` —
        // and focus mode, which mounts no panels at all (`full_screen`).
        if self.terminal.open && !full_screen {
            // The role is part of the salt, not of the runtime default: §2.3
            // gives the session's terminal 168 and the editor's 230, and the
            // salt is what keeps the two sizes from sharing one `PanelState`.
            // The default itself is always the `Persisted` value — reading
            // `theme::terminal_height` here would make the persisted field
            // unreadable and dead. The editor's terminal arrives with Phase 8;
            // its salt is already distinct.
            let role = theme::TerminalRole::Session;
            let stored = self.persisted.panels(layout).terminal;
            let size_range = 120.0..=520.0;
            let panel_id = ui.scope_id().with(terminal_panel_salt(layout, role));
            let response = Panel::bottom(terminal_panel_salt(layout, role))
                .default_size(stored)
                .size_range(size_range.clone())
                .resizable(true)
                .frame(
                    Frame::new()
                        .fill(colors.bg_panel)
                        .stroke(egui::Stroke::new(1.0, colors.border))
                        .inner_margin(theme::margin(space::P8)),
                )
                .show(ui, |ui| {
                    // A `Panel`'s frame shrinks to its content, so a short body
                    // collapses a resizable panel to `size_range.min`
                    // regardless of `default_size`. The bottom panel fills the
                    // space it was given, which is what makes the persisted
                    // height observable at all.
                    ui.set_min_height(ui.available_height());
                    self.bottom_panel(ui);
                });
            let resized = Self::panel_is_being_resized(&ctx, panel_id);
            self.write_back_panel_size(
                layout,
                response.response.rect.height(),
                stored,
                resized,
                size_range,
                |prefs, size| prefs.terminal = size,
            );
        }

        if compact {
            CentralPanel::default_margins()
                .frame(
                    Frame::new()
                        .fill(colors.bg_app)
                        .inner_margin(theme::margin(space::P12)),
                )
                .show(ui, |ui| {
                    if !full_screen && let Some(tab) = self.context_tabs(ui) {
                        self.select_context_tab(&ctx, tab);
                        self.context_overlay_open = true;
                    }
                    ui.add_space(space::P8);
                    self.central(ui);
                });

            // D-31: the collapsed panel still opens, as an overlay anchored
            // under the top bar so nothing between 720 and 900 px is
            // unreachable. Its `×` clears `context_overlay_open`. Focus mode
            // mounts no context panel, so neither half of the pair paints
            // there: a strip that opens a drawer for a panel the route dropped
            // is a control acting on nothing.
            if !full_screen && self.context_overlay_open {
                egui::Area::new(egui::Id::unique("smutje-context-overlay"))
                    .anchor(
                        egui::Align2::RIGHT_TOP,
                        [-space::P8, size::TOP_BAR + space::P8],
                    )
                    .order(egui::Order::Foreground)
                    .show(&ctx, |ui| {
                        Frame::new()
                            .fill(colors.bg_panel)
                            .stroke(egui::Stroke::new(1.0, colors.border))
                            .corner_radius(theme::radius::LARGE)
                            .inner_margin(theme::margin(space::P12))
                            .show(ui, |ui| {
                                ui.set_width(size::CONTEXT_PANEL - space::P24);
                                self.context_panel(ui, true);
                            });
                    });
            }
        } else {
            CentralPanel::default_margins()
                .frame(
                    Frame::new()
                        .fill(colors.bg_app)
                        .inner_margin(theme::margin(space::P12)),
                )
                .show(ui, |ui| self.central(ui));
        }
    }

    /// Takes both collapse flags from `Persisted` for the class in force.
    ///
    /// First frame only: a mid-run class change must not overwrite the user's
    /// current choice, the same reasoning [`ClientApp::context_overlay_open`]
    /// already documents for the compact overlay.
    ///
    /// `left_open` keeps its shipped default on purpose: it is not in
    /// `PanelPrefs` because the left panel is not one of SESSION-08's three
    /// verbs, and growing the struct here would be a different decision.
    fn seed_open_flags(&mut self, layout: LayoutClass) {
        let prefs = self.persisted.panels(layout);
        self.right_open = prefs.right_open;
        self.terminal.open = prefs.terminal_open;
    }

    /// Stores both collapse flags for `layout` and marks the blob dirty.
    ///
    /// Every toggle goes through here: a flag that changed on screen but not in
    /// `Persisted` would flip back on the next launch, which is exactly the
    /// defect SESSION-08 names. `dirty_persist` is what actually reaches disk
    /// (`persist_if_dirty`).
    pub(crate) fn persist_open_flags(&mut self, layout: LayoutClass) {
        let right_open = self.right_open;
        let terminal_open = self.terminal.open;
        let prefs = self.persisted.panels_mut(layout);
        prefs.right_open = right_open;
        prefs.terminal_open = terminal_open;
        self.dirty_persist = true;
    }

    /// Removes every class's and role's cached `PanelState`, once.
    ///
    /// Deliberately every class and both roles, not only the one in force: a
    /// class change later in the run must also start from `Persisted`, and each
    /// entry costs one map removal. The ids come from the same salt helpers the
    /// panels mount with, so the eviction cannot miss a panel it means to clear
    /// (T-04-22).
    fn evict_panel_states(&mut self, ui: &Ui) {
        let ctx = ui.ctx().clone();
        for class in [
            LayoutClass::Desktop,
            LayoutClass::Compact,
            LayoutClass::Phone,
        ] {
            let right = ui.scope_id().with(right_panel_salt(class));
            ctx.data_mut(|data| data.remove::<egui::PanelState>(right));
            for role in [theme::TerminalRole::Session, theme::TerminalRole::Editor] {
                let terminal = ui.scope_id().with(terminal_panel_salt(class, role));
                ctx.data_mut(|data| data.remove::<egui::PanelState>(terminal));
            }
        }
    }

    /// Writes an observed panel size into `Persisted`, but only while this
    /// panel's own splitter is being dragged.
    ///
    /// Three gates are load-bearing (T-04-21). The first is the splitter's
    /// response: `dragged()` while the pointer holds the handle and
    /// `drag_stopped()` on the release frame, which is the frame egui
    /// recomputes the size on. A press anywhere else in the window is not a
    /// resize, so a frame clamped by a window too small for the stored size can
    /// never be written back however many times the user clicks. The second
    /// refuses an `observed` that is not strictly inside `size_range`, so a drag
    /// that ends clamped at the edge is not stored either. The 0.5 point
    /// threshold keeps float noise out. `dirty_persist` is what actually reaches
    /// disk (`persist_if_dirty`), so a write without it would be lost.
    fn write_back_panel_size(
        &mut self,
        layout: LayoutClass,
        observed: f32,
        stored: f32,
        resized: bool,
        size_range: std::ops::RangeInclusive<f32>,
        store: fn(&mut crate::state::PanelPrefs, f32),
    ) {
        if !resized {
            return;
        }
        if (observed - stored).abs() <= 0.5 {
            return;
        }
        let (min, max) = size_range.into_inner();
        if observed <= min || observed >= max {
            return;
        }
        store(self.persisted.panels_mut(layout), observed);
        self.dirty_persist = true;
    }

    /// Whether this panel's own resize handle is dragging or was just released.
    ///
    /// `Panel` keys its handle on the panel id with [`RESIZE_ID_SALT`], which is
    /// the id a caller can read after `Panel::show` returns. Reading the handle
    /// rather than the panel's frame response is what tells a user's drag from a
    /// clamped frame.
    fn panel_is_being_resized(ctx: &Context, id_source: egui::Id) -> bool {
        ctx.read_response(id_source.with(RESIZE_ID_SALT))
            .is_some_and(|response| response.dragged() || response.drag_stopped())
    }

    /// The bottom panel: its two tabs, then the selected view.
    ///
    /// `selectable_label` is the chip: it carries egui's tab-like semantics and
    /// is already keyboard reachable, so the strip invents no custom control.
    /// The body is a `match`, not a scroll region that paints both, so the
    /// chips and what is drawn cannot disagree (T-04-23).
    fn bottom_panel(&mut self, ui: &mut Ui) {
        let colors = theme::colors(ui.ctx());
        ui.horizontal(|ui| {
            for tab in [BottomTab::Terminal, BottomTab::Problems] {
                if ui
                    .selectable_label(self.bottom_tab == tab, tab.label())
                    .clicked()
                {
                    self.bottom_tab = tab;
                }
            }
        });
        match self.bottom_tab {
            BottomTab::Terminal => self.terminal_panel(ui),
            BottomTab::Problems => self.problems_panel(ui, &colors),
        }
    }

    /// Every open tab's diagnostics, ordered for the Problems list.
    ///
    /// Pure, so the aggregation and its ordering are unit-testable without a
    /// frame. Severity first (through `editor_util::severity_rank`, the table the
    /// gutter already sorts by), then path, then line: two files' errors group
    /// ahead of any warning, and the list is stable between frames.
    #[must_use]
    pub fn problems_rows(
        tabs: &std::collections::HashMap<String, EditorTabState>,
    ) -> Vec<ProblemRow> {
        let mut rows: Vec<ProblemRow> = tabs
            .values()
            .flat_map(|tab| {
                tab.diagnostics.iter().map(|diagnostic| ProblemRow {
                    path: tab.path.clone(),
                    line: diagnostic.range.start.line as usize + 1,
                    message: diagnostic.message.clone(),
                    severity: diagnostic.severity,
                })
            })
            .collect();
        rows.sort_by(|left, right| {
            editor_util::severity_rank(left.severity)
                .cmp(&editor_util::severity_rank(right.severity))
                .then_with(|| left.path.cmp(&right.path))
                .then_with(|| left.line.cmp(&right.line))
        });
        rows
    }

    /// The Problems tab: every open file's diagnostics, or why there are none.
    ///
    /// The copy names the limitation — open files only — because nothing
    /// aggregates project-wide diagnostics, and promising otherwise would be a
    /// fabricated completeness. Read-only: focus handling belongs to the
    /// editor's own problems strip, and a second click path here would be a
    /// control whose target is off-screen in the panel's own tab.
    fn problems_panel(&mut self, ui: &mut Ui, colors: &Colors) {
        let rows = Self::problems_rows(&self.editor.tabs);
        if rows.is_empty() {
            hint(ui, "No diagnostics reported for open files.", colors);
            return;
        }
        ScrollArea::vertical()
            .id_salt("bottom-problems")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for row in &rows {
                    let (color, _) = crate::ui_editor::severity_style(row.severity, colors);
                    ui.label(
                        RichText::new(format!("{}:{} · {}", row.path, row.line, row.message))
                            .small()
                            .color(color),
                    );
                }
            });
    }

    /// Draws the top bar from the shared component.
    ///
    /// The design's bar is a breadcrumb, not a project picker: projects are
    /// chosen in the sidebar, so clicking the project crumb opens it. The class
    /// shrinks the wordmark and the palette button only — never the leading
    /// crumbs, because D-25 makes the breadcrumb the only way back at every
    /// width (D-31).
    fn top_bar(&mut self, ui: &mut Ui, layout: LayoutClass) {
        let ctx = ui.ctx().clone();
        let colors = theme::colors(&ctx);

        let labels = self.crumb_labels();
        let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
        let crumb_count = refs.len();

        let me = self.me.as_ref().map(|me| {
            let name = me.user.display_name.clone();
            (crate::ui::message::initials(&name), name)
        });
        let participants = Self::participants(me.as_ref(), self.selected_session.is_some());
        let buttons = self.top_bar_buttons(layout);

        let action = top_bar::TopBar::new(&refs)
            .participants(&participants)
            .buttons(&buttons)
            .compact(layout != LayoutClass::Desktop)
            .show(ui, &colors);

        match action {
            Some(top_bar::TopBarAction::OpenPalette) => self.palette.open_fresh(),
            // D-25: the breadcrumb is the only back path. The panel and tab
            // state follow the Projects target — they are not the destination,
            // and the tab must never assign `Screen`.
            Some(top_bar::TopBarAction::Crumb(index)) => {
                if let Some(screen) =
                    self.router
                        .crumb_target(index, crumb_count, self.selected_session.is_some())
                {
                    if screen == Screen::Projects {
                        self.left_open = true;
                        self.mobile_tab = MobileTab::Sessions;
                    }
                    self.router.go(screen);
                }
            }
            Some(top_bar::TopBarAction::Button(index)) => {
                self.run_top_bar_button(&ctx, index, layout);
            }
            Some(top_bar::TopBarAction::Share) | None => {}
        }
    }

    /// The breadcrumb path to the current destination (D-25).
    ///
    /// The last label is the current page. Empty scopes are dropped, never
    /// replaced by a placeholder word, so a bar with nothing selected reads
    /// `smutje / Settings` rather than `smutje / no project / Settings`.
    fn crumb_labels(&self) -> Vec<String> {
        let screen_title = match self.router.screen() {
            Screen::Session | Screen::Projects => None,
            Screen::Settings => Some("Settings"),
            Screen::AgentChat => Some("Agent chat"),
            Screen::FirstRun => Some("First run"),
        };
        let mut labels = vec!["smutje".to_owned()];
        if let Some(project) = self.selected_project_meta() {
            labels.push(project.name.clone());
        }
        if let Some(session) = self.selected_session_meta() {
            labels.push(session.title.clone());
        }
        if let Some(title) = screen_title {
            labels.push(title.to_owned());
        }
        labels
    }

    /// The participants shown in the top bar's presence stack.
    ///
    /// The server does not report session membership yet, so this is the
    /// viewer plus the agent whenever a session is open. Real presence
    /// arrives with sharing/multiplayer.
    fn participants<'a>(
        me: Option<&'a (String, String)>,
        in_session: bool,
    ) -> Vec<top_bar::Participant<'a>> {
        let mut participants = Vec::new();
        if let Some((initials, name)) = me {
            participants.push(top_bar::Participant {
                initials,
                label: name,
                slot: 0,
                is_agent: false,
            });
        }
        if in_session {
            participants.push(top_bar::Participant {
                initials: "S",
                label: "Smutje, the agent",
                slot: 0,
                is_agent: true,
            });
        }
        participants
    }

    /// View controls for the current screen, in right-to-left paint order.
    ///
    /// Phone keeps only `SET`: the mobile tab bar owns every panel there.
    /// Compact keeps all five — the `RIGHT` toggle is how the collapsed panel's
    /// overlay is opened, so hiding it would strand the panel (D-31).
    ///
    /// Focus mode ([`Screen::AgentChat`]) keeps `SET` and `REFRESH` only:
    /// `LEFT`, `RIGHT` and `TERM` each flip a persisted flag for a panel that
    /// route does not mount (`TERM` even fetches terminals), so painting them
    /// there would be a button that lies about state. `REFRESH` stays because
    /// it performs a real reload — a control whose action exists is not a lie.
    /// Both call sites (`top_bar` to paint the bar, `run_top_bar_button` to
    /// resolve the index) derive the list from this one function in the same
    /// frame, so the indices cannot drift.
    fn top_bar_buttons(&self, layout: LayoutClass) -> Vec<top_bar::TopBarButton<'static>> {
        let mut buttons = vec![top_bar::TopBarButton {
            label: "SET",
            hint: "Settings",
            active: false,
        }];
        if layout != LayoutClass::Phone {
            buttons.push(top_bar::TopBarButton {
                label: "REFRESH",
                hint: "Reload projects and the open session",
                active: false,
            });
            if self.router.screen() == Screen::AgentChat {
                return buttons;
            }
            buttons.extend([
                top_bar::TopBarButton {
                    label: "LEFT",
                    hint: "Toggle the projects panel",
                    active: self.left_open,
                },
                top_bar::TopBarButton {
                    label: "RIGHT",
                    hint: "Toggle files, diff, and jj",
                    active: if layout == LayoutClass::Desktop {
                        self.right_open
                    } else {
                        self.context_overlay_open
                    },
                },
                top_bar::TopBarButton {
                    label: "TERM",
                    hint: "Toggle the terminal panel",
                    active: self.terminal.open,
                },
            ]);
        }
        buttons
    }

    fn run_top_bar_button(&mut self, ctx: &Context, index: usize, layout: LayoutClass) {
        let buttons = self.top_bar_buttons(layout);
        let Some(button) = buttons.get(index) else {
            return;
        };
        match button.label {
            "SET" => self.open_settings(),
            "REFRESH" => self.refresh_current(ctx),
            "LEFT" => self.left_open = !self.left_open,
            // At Compact the right panel is collapsed to its strip, so the
            // toggle drives the overlay; `right_open` stays untouched so a
            // return to Desktop restores the user's own choice (D-29). The
            // Desktop toggle is a persisted preference, so it writes through.
            "RIGHT" => {
                if layout == LayoutClass::Desktop {
                    self.right_open = !self.right_open;
                    self.persist_open_flags(layout);
                } else {
                    self.context_overlay_open = !self.context_overlay_open;
                }
            }
            "TERM" => {
                self.terminal.open = !self.terminal.open;
                self.persist_open_flags(layout);
                if self.terminal.open
                    && self.terminal.terminals.is_empty()
                    && let Some(project) = self.selected_project
                {
                    self.load_terminals(project);
                }
            }
            _ => {}
        }
    }

    /// Draws the status bar from the shared component.
    fn status_bar(&mut self, ui: &mut Ui, narrow: bool) {
        let colors = theme::colors(ui.ctx());
        let facts = self.status_facts(narrow);
        let left: Vec<status_bar::StatusItem<'_>> =
            facts.left.iter().map(StatusText::item).collect();
        let right: Vec<status_bar::StatusItem<'_>> =
            facts.right.iter().map(StatusText::item).collect();

        let pill = status_bar::StatusBar::new(&left, &right)
            .executor(facts.executor_tone, &facts.executor_label)
            .show(ui, &colors);

        if let Some(pill) = pill
            && pill.clicked()
        {
            self.open_executor_switcher();
        }
    }

    /// Everything the status bar says, gathered before painting.
    ///
    /// The strings have to outlive the borrow the component takes, so they are
    /// owned here rather than formatted inline.
    fn status_facts(&self, narrow: bool) -> StatusFacts {
        let session = self.session.session.as_ref();
        let executor_status = self.session.executor.as_ref();
        let executor_device = executor_status
            .and_then(|status| status.device_id)
            .or_else(|| session.and_then(|session| session.executor_device_id))
            .or_else(|| {
                self.selected_session_meta()
                    .and_then(|session| session.executor_device_id)
            });

        let (executor_tone, executor_label) = match (executor_status, executor_device) {
            (Some(status), device) => {
                let tone = match status.state {
                    smutje_protocol::ExecutorState::Online => StatusTone::Good,
                    smutje_protocol::ExecutorState::Busy => StatusTone::Waiting,
                    smutje_protocol::ExecutorState::Offline => StatusTone::Bad,
                };
                let who = device.map_or_else(
                    || "server".to_owned(),
                    |device| short_id(&device.to_string()),
                );
                (tone, format!("{who} · executor"))
            }
            (None, _) if self.selected_session.is_some() => {
                (StatusTone::Waiting, "no executor".to_owned())
            }
            (None, _) => (StatusTone::Idle, "no session".to_owned()),
        };

        // The selection, from the session row — not `last_model`, which is
        // evidence of what ran (04-15).
        let model = self.selected_model_label();

        let (connection_tone, connection_word) = connection_status(&self.connection);
        let mut left = vec![StatusText {
            text: format!("{connection_word} · {}", self.live.state.label()),
            tone: Some(connection_tone),
        }];
        if !narrow {
            left.push(StatusText {
                text: status_bar::agent_and_model("build", &text::shorten(&model, 28)),
                tone: None,
            });
        }

        let mut right = vec![StatusText {
            text: status_bar::usage_label(
                &text::format_tokens(self.session.total_tokens()),
                &text::format_cost(self.session.usage.cost_usd),
            ),
            tone: None,
        }];
        if !narrow {
            if let Some(status) = self.sync.status.as_ref() {
                let (text, tone) = if status.conflicts.is_empty() {
                    ("jj synced".to_owned(), StatusTone::Good)
                } else {
                    (
                        format!("jj {} conflicts", status.conflicts.len()),
                        StatusTone::Bad,
                    )
                };
                right.push(StatusText {
                    text,
                    tone: Some(tone),
                });
            }
            right.push(StatusText {
                text: format!("proto v{}", smutje_protocol::PROTOCOL_VERSION),
                tone: None,
            });
        }
        if let Some(error) = &self.live.error {
            let error = if self.api.token.is_empty() {
                error.clone()
            } else {
                error.replace(&self.api.token, "<redacted>")
            };
            right.push(StatusText {
                text: text::shorten(&error, 70),
                tone: Some(StatusTone::Bad),
            });
        }

        StatusFacts {
            executor_tone,
            executor_label,
            left,
            right,
        }
    }

    /// Draws the sidebar from the shared component.
    fn sidebar(&mut self, ui: &mut Ui) {
        let ctx = ui.ctx().clone();
        let colors = theme::colors(&ctx);

        ui.horizontal(|ui| {
            primitives::emblem(ui, 20.0);
            ui.label(
                RichText::new("Smutje")
                    .monospace()
                    .strong()
                    .color(colors.text),
            );
        });
        ui.add_space(space::P12);

        let projects: Vec<sidebar::SidebarProject<'_>> = self
            .projects
            .iter()
            .map(|project| sidebar::SidebarProject {
                name: &project.name,
                selected: self.selected_project == Some(project.id),
            })
            .collect();

        // The state lines are owned so the rows can borrow them.
        let session_lines: Vec<(String, Option<StatusTone>)> = self
            .sessions
            .iter()
            .map(|session| {
                let executor = session
                    .executor_device_id
                    .map(|device| short_id(&device.to_string()));
                sidebar::session_state_line(
                    session.status,
                    executor.as_deref(),
                    &short_time(session.updated_at),
                )
            })
            .collect();
        let sessions: Vec<sidebar::SidebarSession<'_>> = self
            .sessions
            .iter()
            .zip(&session_lines)
            .map(|(session, (state, tone))| sidebar::SidebarSession {
                title: &session.title,
                state,
                tone: *tone,
                selected: self.selected_session == Some(session.id),
            })
            .collect();

        let sessions_hint = if self.selected_project.is_none() {
            "Select a project first."
        } else {
            "No sessions in this project."
        };

        let action = sidebar::Sidebar::new(&projects, &sessions)
            .hints("No projects yet.", sessions_hint)
            .can_create_session(self.selected_project.is_some())
            .show(ui, &colors);

        match action {
            Some(sidebar::SidebarAction::SelectProject(index)) => {
                if let Some(project) = self.projects.get(index).map(|project| project.id) {
                    self.select_project(&ctx, project);
                    self.router.go(Screen::Projects);
                }
            }
            Some(sidebar::SidebarAction::SelectSession(index)) => {
                if let Some(session) = self.sessions.get(index).map(|session| session.id) {
                    self.select_session(&ctx, session);
                    self.router.go(Screen::Session);
                }
            }
            Some(sidebar::SidebarAction::NewProject) => self.open_new_project(),
            Some(sidebar::SidebarAction::NewSession) => self.open_new_session(),
            None => {}
        }
    }

    fn mobile_tabs(&mut self, ui: &mut Ui) {
        let colors = theme::colors(ui.ctx());
        let tabs = [
            MobileTab::Sessions,
            MobileTab::Chat,
            MobileTab::Files,
            MobileTab::Editor,
            MobileTab::Terminal,
            MobileTab::Diff,
            MobileTab::Sync,
        ];
        let width = 64.0;
        egui::ScrollArea::horizontal()
            .id_salt("smutje-mobile-tabs-scroll")
            .auto_shrink([false, true])
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    for tab in tabs {
                        let active = self.mobile_tab == tab;
                        let button = egui::Button::new(
                            RichText::new(tab.label()).small().color(if active {
                                colors.bg_app
                            } else {
                                colors.text
                            }),
                        )
                        .fill(if active {
                            colors.accent
                        } else {
                            colors.bg_raised
                        })
                        .stroke(egui::Stroke::new(1.0, colors.border))
                        .corner_radius(3)
                        .min_size(egui::vec2(width, 44.0));
                        if ui.add(button).clicked() {
                            self.mobile_tab = tab;
                            match tab {
                                MobileTab::Files => {
                                    if let Some(project) = self.selected_project {
                                        self.load_tree_root(ui.ctx(), project);
                                    }
                                }
                                MobileTab::Diff => {
                                    if let Some(project) = self.selected_project {
                                        self.load_sync_diff(project);
                                    }
                                }
                                MobileTab::Sync => {
                                    if let Some(project) = self.selected_project {
                                        self.load_sync(project);
                                    }
                                }
                                MobileTab::Editor => {}
                                MobileTab::Terminal => {
                                    if self.terminal.terminals.is_empty()
                                        && self.terminal.list_pending.is_none()
                                        && let Some(project) = self.selected_project
                                    {
                                        self.load_terminals(project);
                                    }
                                }
                                MobileTab::Sessions | MobileTab::Chat => {}
                            }
                        }
                    }
                });
            });
    }

    fn central(&mut self, ui: &mut Ui) {
        let screen = self.router.screen();
        // Salt once at the route root: auto ids are position-based, so two
        // routes drawing the same widget slot would otherwise share scroll,
        // collapsing-header and text-edit state (D-24).
        ui.push_id(screen, |ui| match screen {
            Screen::Projects => self.projects_route(ui),
            Screen::Session => self.session_route(ui),
            Screen::Settings => self.settings_route(ui),
            Screen::AgentChat => self.agent_chat_route(ui),
            Screen::FirstRun => self.first_run_route(ui),
        });
    }

    /// The project list, or the welcome screen when nothing is selected.
    ///
    /// A selected session no longer decides the body; the route does (D-24).
    fn projects_route(&mut self, ui: &mut Ui) {
        if let Some(project) = self.selected_project_meta().cloned() {
            self.project_overview(ui, project);
        } else {
            self.welcome_ui(ui);
        }
    }

    /// The open session, or the fact that none is open.
    ///
    /// The absence line is a fact, not a fabricated control (D-24).
    fn session_route(&mut self, ui: &mut Ui) {
        if self.selected_session.is_some() {
            self.session_view(ui);
        } else {
            let colors = theme::colors(ui.ctx());
            primitives::section_label(ui, "Session", &colors);
            ui.label(
                RichText::new("No session is open.")
                    .small()
                    .color(colors.text_muted),
            );
        }
    }

    /// First run's route body. Phase 7 owns the content (D-26 lands the route
    /// now); a title-only body is the honest minimum and invents no controls.
    fn first_run_route(&mut self, ui: &mut Ui) {
        let colors = theme::colors(ui.ctx());
        primitives::section_label(ui, "First run", &colors);
    }

    fn welcome_ui(&mut self, ui: &mut Ui) {
        let colors = theme::colors(ui.ctx());
        ui.vertical_centered(|ui| {
            ui.add_space((ui.available_height() * 0.18).max(20.0));
            primitives::emblem(ui, space::P24 * 2.0 + space::P8);
            ui.add_space(space::P12);
            ui.label(RichText::new("NO PROJECT SELECTED").small().color(colors.text_muted));
            ui.add_space(space::P4);
            ui.label(
                RichText::new("Start with a repository")
                    .size(22.0)
                    .monospace()
                    .strong()
                    .color(colors.text),
            );
            ui.add_space(space::P4);
            hint(
                ui,
                "Create a project, or pick one in the left panel. Projects live on the server; this client only steers them.",
                &colors,
            );
            ui.add_space(space::P12);
            let mut create = false;
            ui.horizontal(|ui| {
                let width = (ui.available_width() * 0.5 - 4.0).clamp(110.0, 160.0);
                if ui
                    .add_sized([width, 30.0], primary_button("New project", &colors))
                    .clicked()
                {
                    create = true;
                }
                if ui
                    .add_sized([width, 30.0], secondary_button("Refresh"))
                    .clicked()
                {
                    self.load_projects();
                }
            });
            if create {
                self.open_new_project();
            }
            if let Some(error) = &self.login.error {
                ui.add_space(space::P8);
                error_banner(ui, &colors, error);
            }
        });
    }

    fn project_overview(&mut self, ui: &mut Ui, project: Project) {
        let ctx = ui.ctx().clone();
        let colors = theme::colors(&ctx);
        let sessions = self.sessions.clone();

        let narrow = ui.available_width() < 560.0;
        let mut new_session = false;
        let mut refresh = false;
        if narrow {
            Self::project_heading(ui, &project, &colors);
            ui.horizontal(|ui| {
                if ui.add(primary_button("New session", &colors)).clicked() {
                    new_session = true;
                }
                if ui.button("Refresh").clicked() {
                    refresh = true;
                }
            });
        } else {
            ui.horizontal(|ui| {
                Self::project_heading(ui, &project, &colors);
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if ui.add(primary_button("New session", &colors)).clicked() {
                        new_session = true;
                    }
                    if ui.button("Refresh").clicked() {
                        refresh = true;
                    }
                });
            });
        }
        if new_session {
            self.open_new_session();
        }
        if refresh {
            self.load_sessions(project.id);
        }

        ui.add_space(space::P12);
        ui.separator();
        ui.add_space(space::P4);
        primitives::section_label(ui, "Conversations", &colors);

        if self.sessions_pending.is_some() && sessions.is_empty() {
            ui.horizontal(|ui| {
                ui.spinner();
                hint(ui, "Loading sessions", &colors);
            });
            return;
        }
        if sessions.is_empty() {
            ui.add_space(space::P16);
            ui.vertical_centered(|ui| {
                primitives::emblem(ui, space::P24 * 2.0);
                ui.add_space(space::P8);
                hint(
                    ui,
                    "No sessions yet. Create one to start a conversation with the agent.",
                    &colors,
                );
            });
            return;
        }

        egui::ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for session in &sessions {
                    let mut open = false;
                    Frame::new()
                        .fill(colors.bg_panel)
                        .stroke(egui::Stroke::new(1.0, colors.border))
                        .corner_radius(4)
                        .inner_margin(theme::margin(space::P12))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.vertical(|ui| {
                                    ui.label(
                                        RichText::new(&session.title)
                                            .monospace()
                                            .strong()
                                            .color(colors.text),
                                    );
                                    let model = session
                                        .model
                                        .clone()
                                        .unwrap_or_else(|| "server default".to_owned());
                                    ui.label(
                                        RichText::new(format!(
                                            "{} · {} · {}",
                                            short_time(session.updated_at),
                                            model,
                                            session
                                                .agent
                                                .clone()
                                                .unwrap_or_else(|| "build".to_owned())
                                        ))
                                        .small()
                                        .color(colors.text_muted),
                                    );
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui.button("Open").clicked() {
                                        open = true;
                                    }
                                    primitives::status_chip(ui, session.status, &colors);
                                });
                            });
                        });
                    if open {
                        self.select_session(&ctx, session.id);
                    }
                    ui.add_space(space::P8);
                }
            });
    }

    fn project_heading(ui: &mut Ui, project: &Project, colors: &Colors) {
        ui.vertical(|ui| {
            primitives::section_label(ui, "Project", colors);
            ui.add(
                Label::new(
                    RichText::new(&project.name)
                        .size(22.0)
                        .monospace()
                        .strong()
                        .color(colors.text),
                )
                .truncate(),
            );
            if let Some(description) = &project.description {
                ui.add(
                    Label::new(RichText::new(description).small().color(colors.text_muted))
                        .truncate(),
                );
            }
            ui.label(
                RichText::new(format!(
                    "updated {} · created {} · {}",
                    short_time(project.updated_at),
                    short_time(project.created_at),
                    short_id(&project.id.to_string())
                ))
                .small()
                .color(colors.text_muted),
            );
        });
    }

    /// Opens the create-project dialog.
    pub fn open_new_project(&mut self) {
        self.new_project = NewProjectForm::default();
        self.dialog = Dialog::CreateProject;
    }

    /// Opens the create-session dialog.
    pub fn open_new_session(&mut self) {
        self.new_session = NewSessionForm {
            title: String::new(),
            model: self
                .selected_session_meta()
                .and_then(|session| session.model.clone())
                .or_else(|| {
                    self.session
                        .session
                        .as_ref()
                        .and_then(|session| session.model.clone())
                }),
            pending: None,
        };
        if self.settings_data.models.is_none() {
            self.load_models();
        }
        self.dialog = Dialog::NewSession;
    }

    /// Reloads the current view from the server.
    pub fn refresh_current(&mut self, ctx: &Context) {
        if let Some(session) = self.selected_session {
            self.load_messages(session);
            self.live
                .reconnect(ctx, &self.api.base, &self.api.token, self.now);
        }
        if let Some(project) = self.selected_project {
            self.load_sessions(project);
            self.load_tree_root(ctx, project);
        }
        self.load_projects();
        self.settings_data.providers = None;
        self.settings_data.models = None;
    }

    /// Fetches the project list.
    pub fn load_projects(&mut self) {
        let api = self.api.clone();
        self.projects_pending = task::spawn(async move { api.projects().await });
    }

    /// Fetches sessions for a project.
    pub fn load_sessions(&mut self, project: ProjectId) {
        let api = self.api.clone();
        self.sessions_pending = task::spawn(async move {
            let result = api.sessions(project).await;
            (project, result)
        });
    }

    /// Polls project, session-list, and create-form promises.
    pub fn poll_projects(&mut self, ctx: &Context) {
        if let Some(result) = task::take_ready(&mut self.projects_pending) {
            match result {
                Ok(projects) => {
                    self.connection = crate::state::ConnectionState::Online;
                    self.projects = projects;
                    self.reconcile_project(ctx);
                }
                Err(error) => {
                    self.note_error(&error);
                    self.toast_error(format!("Could not load projects: {error}"));
                }
            }
        }

        if let Some((project, result)) = task::take_ready(&mut self.sessions_pending)
            && self.selected_project == Some(project)
        {
            match result {
                Ok(sessions) => {
                    self.sessions = sessions;
                    // The list is the freshest row we hold; adopt its status
                    // before a replay can paint a dead turn as still running.
                    self.reconcile_open_session_status();
                    self.reconcile_session(ctx);
                }
                Err(error) => {
                    self.note_error(&error);
                    self.toast_error(format!("Could not load sessions: {error}"));
                }
            }
        }

        if let Some(result) = task::take_ready(&mut self.new_project.pending) {
            match result {
                Ok(project) => {
                    self.dialog = Dialog::None;
                    self.new_project = NewProjectForm::default();
                    self.toast_success(format!("Created project {}", project.name));
                    if !self
                        .projects
                        .iter()
                        .any(|existing| existing.id == project.id)
                    {
                        self.projects.push(project.clone());
                    }
                    self.projects
                        .sort_by_key(|project| std::cmp::Reverse(project.updated_at));
                    self.select_project(ctx, project.id);
                }
                Err(error) => {
                    self.note_error(&error);
                    self.toast_error(format!("Could not create project: {error}"));
                }
            }
        }

        if let Some(result) = task::take_ready(&mut self.new_session.pending) {
            match result {
                Ok(session) => {
                    self.dialog = Dialog::None;
                    self.new_session = NewSessionForm::default();
                    self.toast_success(format!("Created session {}", session.title));
                    if !self
                        .sessions
                        .iter()
                        .any(|existing| existing.id == session.id)
                    {
                        self.sessions.push(session.clone());
                    }
                    self.sessions
                        .sort_by_key(|session| std::cmp::Reverse(session.updated_at));
                    self.select_session(ctx, session.id);
                }
                Err(error) => {
                    self.note_error(&error);
                    self.toast_error(format!("Could not create session: {error}"));
                }
            }
        }
    }

    fn reconcile_project(&mut self, ctx: &Context) {
        if let Some(selected) = self.selected_project
            && !self.projects.iter().any(|project| project.id == selected)
        {
            self.selected_project = None;
            self.persisted.selected_project = None;
            self.close_session();
            self.sessions.clear();
            self.files.reset();
            self.sync.reset();
            self.editor.reset();
            self.terminal.reset();
        }

        match self.selected_project {
            Some(project) => self.load_sessions(project),
            None => {
                if let Some(first) = self.projects.first().map(|project| project.id) {
                    self.select_project(ctx, first);
                }
            }
        }
    }

    fn reconcile_session(&mut self, ctx: &Context) {
        if let Some(pending) = self.pending_restore_session.take()
            && self.sessions.iter().any(|session| session.id == pending)
        {
            self.select_session(ctx, pending);
            return;
        }
        if let Some(selected) = self.selected_session
            && !self.sessions.iter().any(|session| session.id == selected)
        {
            self.close_session();
        }
    }

    /// Draws modal dialogs.
    pub fn dialogs_ui(&mut self, ctx: &Context) {
        match self.dialog {
            Dialog::CreateProject => self.create_project_dialog(ctx),
            Dialog::NewSession => self.new_session_dialog(ctx),
            Dialog::ConfirmUndo => self.undo_dialog(ctx),
            Dialog::Gallery => self.gallery_dialog(ctx),
            Dialog::Executors => self.executor_dialog(ctx),
            Dialog::None => {}
        }
    }

    /// Draws the component gallery in a resizable window.
    ///
    /// It is a design tool, not part of a workflow, so it stays a dialog over
    /// whatever the viewer was doing rather than a route of its own.
    fn gallery_dialog(&mut self, ctx: &Context) {
        let colors = theme::colors(ctx);
        let mut open = true;
        Window::new("Component gallery")
            .open(&mut open)
            .resizable(true)
            .default_width(720.0)
            .default_height(640.0)
            .show(ctx, |ui| {
                self.gallery.show(ui, &colors);
            });
        if !open {
            self.dialog = Dialog::None;
        }
    }

    fn create_project_dialog(&mut self, ctx: &Context) {
        let colors = theme::colors(ctx);
        let mut close = false;
        let mut submit = false;
        let pending = self.new_project.pending.is_some();

        Window::new("New project")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width((ctx.viewport_rect().width() - 64.0).clamp(260.0, 420.0));
                primitives::section_label(ui, "Name", &colors);
                ui.add(
                    TextEdit::singleline(&mut self.new_project.name)
                        .desired_width(f32::INFINITY)
                        .font(TextStyle::Monospace)
                        .hint_text("my-project"),
                );
                ui.add_space(space::P8);
                primitives::section_label(ui, "Description (optional)", &colors);
                ui.add(
                    TextEdit::multiline(&mut self.new_project.description)
                        .desired_width(f32::INFINITY)
                        .desired_rows(2),
                );
                ui.add_space(space::P8);
                primitives::section_label(ui, "Git URL (optional)", &colors);
                ui.add(
                    TextEdit::singleline(&mut self.new_project.git_url)
                        .desired_width(f32::INFINITY)
                        .font(TextStyle::Monospace)
                        .hint_text("https://github.com/owner/repo"),
                );
                hint(
                    ui,
                    "Importing a Git repository requires project sync on the server.",
                    &colors,
                );
                ui.add_space(space::P12);
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        close = true;
                    }
                    let can_submit = !self.new_project.name.trim().is_empty() && !pending;
                    if ui
                        .add_enabled(can_submit, primary_button("Create project", &colors))
                        .clicked()
                    {
                        submit = true;
                    }
                    if pending {
                        ui.spinner();
                    }
                });
            });

        if close {
            self.dialog = Dialog::None;
        }
        if submit && !pending {
            let name = self.new_project.name.trim().to_owned();
            if name.is_empty() {
                return;
            }
            let request = CreateProjectRequest {
                name,
                description: nonempty(&self.new_project.description),
                git_url: nonempty(&self.new_project.git_url),
                sandbox_image: None,
            };
            let api = self.api.clone();
            self.new_project.pending =
                task::spawn(async move { api.create_project(&request).await });
        }
    }

    fn new_session_dialog(&mut self, ctx: &Context) {
        let colors = theme::colors(ctx);
        let mut close = false;
        let mut submit = false;
        let pending = self.new_session.pending.is_some();
        let models = self.settings_data.models.clone().unwrap_or_default();
        let project = self.selected_project;

        Window::new("New session")
            .collapsible(false)
            .resizable(false)
            .anchor(egui::Align2::CENTER_CENTER, egui::Vec2::ZERO)
            .show(ctx, |ui| {
                ui.set_width((ctx.viewport_rect().width() - 64.0).clamp(280.0, 440.0));
                if project.is_none() {
                    hint(ui, "Select a project first.", &colors);
                }
                primitives::section_label(ui, "Title (optional)", &colors);
                ui.add(
                    TextEdit::singleline(&mut self.new_session.title)
                        .desired_width(f32::INFINITY)
                        .font(TextStyle::Monospace)
                        .hint_text("the server picks a title when empty"),
                );
                ui.add_space(space::P8);
                primitives::section_label(ui, "Model", &colors);
                let selected_label = self
                    .new_session
                    .model
                    .clone()
                    .unwrap_or_else(|| "server default".to_owned());
                ComboBox::from_id_salt("new-session-model")
                    .selected_text(RichText::new(selected_label).monospace())
                    .width(ui.available_width())
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut self.new_session.model, None, "server default");
                        for model in &models {
                            let qualified = model.qualified_id();
                            ui.selectable_value(
                                &mut self.new_session.model,
                                Some(qualified.clone()),
                                format!("{qualified} · {}", model.name),
                            );
                        }
                    });
                if models.is_empty() {
                    hint(
                        ui,
                        "No models reported yet. Configure a provider in settings.",
                        &colors,
                    );
                }
                ui.add_space(space::P12);
                ui.horizontal(|ui| {
                    if ui.button("Cancel").clicked() {
                        close = true;
                    }
                    let can_submit = project.is_some() && !pending;
                    if ui
                        .add_enabled(can_submit, primary_button("Start session", &colors))
                        .clicked()
                    {
                        submit = true;
                    }
                    if pending {
                        ui.spinner();
                    }
                });
            });

        if close {
            self.dialog = Dialog::None;
        }
        if submit
            && !pending
            && let Some(project) = project
        {
            let request = CreateSessionRequest {
                project_id: project,
                title: nonempty(&self.new_session.title),
                agent: None,
                model: self.new_session.model.clone(),
            };
            let api = self.api.clone();
            self.new_session.pending =
                task::spawn(async move { api.create_session(&request).await });
        }
    }

    /// Draws the command palette.
    pub fn palette_ui(&mut self, ctx: &Context) {
        if !self.palette.open {
            return;
        }
        let colors = theme::colors(ctx);

        let down =
            ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown));
        let up =
            ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp));
        let enter =
            ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Enter));

        let actions = self.palette_actions();
        let query = self.palette.query.to_lowercase();
        let filtered: Vec<&PaletteAction> = actions
            .iter()
            .filter(|action| {
                query.is_empty()
                    || action.label.to_lowercase().contains(&query)
                    || action.hint.to_lowercase().contains(&query)
            })
            .collect();
        let count = filtered.len();

        if down && count > 0 {
            self.palette.selected = (self.palette.selected + 1).min(count - 1);
        }
        if up {
            self.palette.selected = self.palette.selected.saturating_sub(1);
        }
        if self.palette.selected >= count {
            self.palette.selected = count.saturating_sub(1);
        }

        let mut run: Option<PaletteActionKind> = None;
        egui::Area::new(egui::Id::unique("smutje-palette"))
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 64.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                Frame::new()
                    .fill(colors.bg_panel)
                    .stroke(egui::Stroke::new(1.0, colors.border))
                    .corner_radius(5)
                    .inner_margin(theme::margin(space::P12))
                    .show(ui, |ui| {
                        ui.set_width(568.0_f32.min(ui.ctx().viewport_rect().width() - 24.0));
                        let response = ui.add(
                            TextEdit::singleline(&mut self.palette.query)
                                .desired_width(f32::INFINITY)
                                .font(TextStyle::Monospace)
                                .hint_text("switch project or session, run a command"),
                        );
                        if self.palette.focus {
                            response.request_focus();
                            self.palette.focus = false;
                        }
                        ui.add_space(space::P8);
                        egui::ScrollArea::vertical()
                            .max_height(340.0)
                            .show(ui, |ui| {
                                if filtered.is_empty() {
                                    hint(ui, "No matches.", &colors);
                                }
                                for (index, action) in filtered.iter().enumerate() {
                                    let selected = index == self.palette.selected;
                                    let row = if selected {
                                        egui::Button::new(RichText::new(&action.label).monospace())
                                            .fill(colors.accent_tint)
                                            .frame(true)
                                    } else {
                                        egui::Button::new(RichText::new(&action.label).monospace())
                                            .fill(egui::Color32::TRANSPARENT)
                                            .frame(false)
                                    };
                                    // The palette is reachable from the session screen's top bar
                                    // at phone width too, so its rows take the same §2.3 touch
                                    // target instead of staying the one 28 px row in the app
                                    // (SESSION-09).
                                    let row_height = if theme::is_phone_width(ctx) {
                                        size::TOUCH_TARGET
                                    } else {
                                        28.0
                                    };
                                    let response =
                                        ui.add_sized([ui.available_width(), row_height], row);
                                    ui.label(
                                        RichText::new(&action.hint)
                                            .small()
                                            .color(colors.text_muted),
                                    );
                                    ui.add_space(space::P4);
                                    if response.clicked() {
                                        run = Some(action.kind.clone());
                                    }
                                }
                            });
                    });
            });

        if enter
            && count > 0
            && let Some(action) = filtered.get(self.palette.selected)
        {
            run = Some(action.kind.clone());
        }
        if let Some(kind) = run {
            self.palette.open = false;
            self.run_palette(ctx, kind);
        }
    }

    fn palette_actions(&self) -> Vec<PaletteAction> {
        let mut actions = Vec::new();
        for project in &self.projects {
            actions.push(PaletteAction {
                label: format!("Switch project · {}", project.name),
                hint: "project".to_owned(),
                kind: PaletteActionKind::Project(project.id),
            });
        }
        for session in &self.sessions {
            actions.push(PaletteAction {
                label: format!("Open session · {}", session.title),
                hint: format!(
                    "{} · {}",
                    text::session_status_style(session.status, &theme::dark()).0,
                    session
                        .model
                        .clone()
                        .unwrap_or_else(|| "server default".to_owned())
                ),
                kind: PaletteActionKind::Session(session.id),
            });
        }
        // The command rows are a projection of the `/` table, not a second
        // list: a command the composer offers is a command the palette runs.
        for (command, label) in slash_commands().iter().zip(SLASH_LABELS) {
            let Some(kind) = slash_kind(command.name) else {
                // `slash_kind` is total over this table (the totality test
                // proves it); skipping rather than panicking inside a paint
                // keeps a drifted table from taking the frame down.
                continue;
            };
            actions.push(PaletteAction {
                label: label.to_owned(),
                hint: command.hint.to_owned(),
                kind,
            });
        }
        actions
    }

    pub(crate) fn run_palette(&mut self, ctx: &Context, kind: PaletteActionKind) {
        match kind {
            PaletteActionKind::Project(project) => {
                self.select_project(ctx, project);
                self.router.go(Screen::Projects);
            }
            PaletteActionKind::Session(session) => self.select_session(ctx, session),
            PaletteActionKind::NewProject => self.open_new_project(),
            PaletteActionKind::NewSession => self.open_new_session(),
            PaletteActionKind::Refresh => self.refresh_current(ctx),
            PaletteActionKind::FocusInput => {
                self.mobile_tab = MobileTab::Chat;
                self.request_focus(FocusTarget::SessionComposer);
            }
            PaletteActionKind::Files => {
                self.right_tab = ContextTab::Files;
                self.right_open = true;
                self.mobile_tab = MobileTab::Files;
            }
            PaletteActionKind::Diff => {
                self.right_tab = ContextTab::Diff;
                self.right_open = true;
                self.mobile_tab = MobileTab::Diff;
                if let Some(project) = self.selected_project {
                    self.load_sync_diff(project);
                }
            }
            PaletteActionKind::Sync => {
                self.right_tab = ContextTab::Sync;
                self.right_open = true;
                self.mobile_tab = MobileTab::Sync;
                if let Some(project) = self.selected_project {
                    self.load_sync(project);
                }
            }
            PaletteActionKind::ToggleLeft => self.left_open = !self.left_open,
            PaletteActionKind::Settings => self.open_settings(),
            PaletteActionKind::AgentChat => self.router.go(Screen::AgentChat),
            PaletteActionKind::FirstRun => self.router.go(Screen::FirstRun),
            PaletteActionKind::Gallery => self.dialog = Dialog::Gallery,
            PaletteActionKind::Executors => self.open_executor_switcher(),
            PaletteActionKind::Logout => self.logout(),
        }
    }
}

/// Owned text for one status-bar fact.
///
/// The component borrows `&str`, so the formatted strings have to live
/// somewhere while it paints.
struct StatusText {
    text: String,
    tone: Option<StatusTone>,
}

impl StatusText {
    fn item(&self) -> status_bar::StatusItem<'_> {
        status_bar::StatusItem {
            text: &self.text,
            tone: self.tone,
        }
    }
}

/// Everything the status bar says, gathered before painting.
struct StatusFacts {
    executor_tone: StatusTone,
    executor_label: String,
    left: Vec<StatusText>,
    right: Vec<StatusText>,
}

#[derive(Debug, Clone)]
struct PaletteAction {
    label: String,
    hint: String,
    kind: PaletteActionKind,
}

#[derive(Debug, Clone)]
pub(crate) enum PaletteActionKind {
    Project(ProjectId),
    Session(SessionId),
    NewProject,
    NewSession,
    Refresh,
    FocusInput,
    Files,
    Diff,
    Sync,
    ToggleLeft,
    Settings,
    AgentChat,
    FirstRun,
    Gallery,
    Executors,
    Logout,
}

/// The client-local `/` commands, as one table.
///
/// The composer's `/` popup and the palette's command rows are both
/// projections of this slice; [`slash_kind`] is the single map from a name to
/// the action that runs it, and the totality test in this module keeps the two
/// in step. Project and session entries are deliberately absent: a `/` command
/// is client-local, and a dynamic name is not a command.
///
/// A slash command the client does not know still works as *text*: the server
/// expands a leading-slash command with arguments against the project's
/// OpenCode config (`bins/server/src/commands.rs`). The popup is therefore
/// honest and lossless — it just does not advertise what it cannot run.
pub(crate) fn slash_commands() -> &'static [crate::ui::composer::SlashCommand] {
    const COMMANDS: [crate::ui::composer::SlashCommand; 14] = [
        crate::ui::composer::SlashCommand {
            name: "new-session",
            hint: "command",
        },
        crate::ui::composer::SlashCommand {
            name: "new-project",
            hint: "command",
        },
        crate::ui::composer::SlashCommand {
            name: "refresh",
            hint: "command",
        },
        crate::ui::composer::SlashCommand {
            name: "focus",
            hint: "command",
        },
        crate::ui::composer::SlashCommand {
            name: "files",
            hint: "panel",
        },
        crate::ui::composer::SlashCommand {
            name: "diff",
            hint: "panel",
        },
        crate::ui::composer::SlashCommand {
            name: "sync",
            hint: "panel",
        },
        crate::ui::composer::SlashCommand {
            name: "toggle-projects",
            hint: "layout",
        },
        crate::ui::composer::SlashCommand {
            name: "settings",
            hint: "command",
        },
        crate::ui::composer::SlashCommand {
            name: "agent-chat",
            hint: "screen",
        },
        crate::ui::composer::SlashCommand {
            name: "first-run",
            hint: "screen",
        },
        crate::ui::composer::SlashCommand {
            name: "executors",
            hint: "executor",
        },
        crate::ui::composer::SlashCommand {
            name: "gallery",
            hint: "design",
        },
        crate::ui::composer::SlashCommand {
            name: "logout",
            hint: "account",
        },
    ];
    &COMMANDS
}

/// The palette label for each [`slash_commands`] entry, by the same index.
///
/// A second table rather than a field on `SlashCommand`: the composer paints a
/// name and a hint and nothing else, and palette copy does not belong in the
/// widget.
const SLASH_LABELS: [&str; 14] = [
    "New session",
    "New project",
    "Reload current view",
    "Focus message input",
    "Show files",
    "Show working-copy diff",
    "Show jj change log",
    "Toggle projects panel",
    "Settings",
    "Agent chat",
    "First run",
    "Move session to another executor",
    "Component gallery",
    "Sign out",
];

/// The action a `/` name dispatches, or `None` when the name is not a command.
///
/// This is the one map from a slash name to [`PaletteActionKind`]; the table
/// above only has to stay in step with it.
pub(crate) fn slash_kind(name: &str) -> Option<PaletteActionKind> {
    Some(match name {
        "new-session" => PaletteActionKind::NewSession,
        "new-project" => PaletteActionKind::NewProject,
        "refresh" => PaletteActionKind::Refresh,
        "focus" => PaletteActionKind::FocusInput,
        "files" => PaletteActionKind::Files,
        "diff" => PaletteActionKind::Diff,
        "sync" => PaletteActionKind::Sync,
        "toggle-projects" => PaletteActionKind::ToggleLeft,
        "settings" => PaletteActionKind::Settings,
        "agent-chat" => PaletteActionKind::AgentChat,
        "first-run" => PaletteActionKind::FirstRun,
        "executors" => PaletteActionKind::Executors,
        "gallery" => PaletteActionKind::Gallery,
        "logout" => PaletteActionKind::Logout,
        _ => return None,
    })
}

fn chrome_frame(colors: &Colors, phone: bool) -> Frame {
    // §2.3's fixed 48 px top bar is the desktop's. On the phone the same height
    // must hold a 44 px control (§2.3's touch target, SESSION-09), so the
    // vertical margin goes and the content gets the whole 48 px instead of 40.
    Frame::new().fill(colors.bg_panel).inner_margin(if phone {
        theme::margin_xy(space::P8, 0.0)
    } else {
        theme::margin_xy(space::P12, space::P4)
    })
}

fn status_frame(colors: &Colors, phone: bool) -> Frame {
    // The status strip is intentionally dense: horizontal padding only. On the
    // phone it is mounted one touch target tall, so even the 2 px vertical
    // inset goes — otherwise the 44 px executor pill would be clipped.
    Frame::new().fill(colors.bg_panel).inner_margin(if phone {
        theme::margin_xy(space::P12, 0.0)
    } else {
        theme::margin_xy(space::P12, space::P2)
    })
}

fn side_panel_frame(colors: &Colors) -> Frame {
    Frame::new()
        .fill(colors.bg_panel)
        .inner_margin(theme::margin(space::P12))
}

fn mobile_tab_frame(colors: &Colors) -> Frame {
    // Extra bottom inset keeps the tab bar clear of the home indicator on phones.
    Frame::new()
        .fill(colors.bg_panel)
        .inner_margin(theme::margin_ltrb(
            space::P12,
            space::P8,
            space::P12,
            space::P12,
        ))
}

/// Tone and word for the server connection.
///
/// Four states, not two: "checking" and "not connected" are different from a
/// server that answered and said no.
fn connection_status(connection: &ConnectionState) -> (StatusTone, &'static str) {
    match connection {
        ConnectionState::Online => (StatusTone::Good, "online"),
        ConnectionState::Checking => (StatusTone::Waiting, "checking"),
        ConnectionState::Offline(_) => (StatusTone::Bad, "offline"),
        ConnectionState::Unknown => (StatusTone::Idle, "not connected"),
    }
}

fn short_id(id: &str) -> String {
    id.chars().take(8).collect()
}

/// One aggregated diagnostic row for the bottom panel's Problems tab.
pub struct ProblemRow {
    /// Project-relative path of the file the diagnostic belongs to.
    pub path: String,
    /// 1-based line, as a reader counts it.
    pub line: usize,
    /// The diagnostic's message.
    pub message: String,
    /// Severity, for colour and ordering.
    pub severity: EditorSeverity,
}

/// The salt egui's `Panel` appends to its id for the resize handle
/// (`egui-0.37.0/src/containers/panel.rs:36`).
///
/// The handle response is what [`ClientApp::write_back_panel_size`] reads,
/// because the panel's own frame response is hover-only and cannot tell a drag
/// from a click elsewhere in the window.
const RESIZE_ID_SALT: &str = "__resize";

/// The right context panel's id salt: the panel's name plus the device class.
///
/// `PanelState` is stored under `parent_ui.scope_id().with_salt(id_salt)`
/// (`egui-0.37.0/src/containers/panel.rs:974-976`), so one id for every class
/// would let a width dragged at Desktop decide what Compact opens at. The class
/// is the salt; there is no second storage mechanism (SESSION-08).
pub(crate) fn right_panel_salt(class: LayoutClass) -> (&'static str, LayoutClass) {
    ("smutje-right", class)
}

/// The terminal panel's id salt: name, device class, and the role whose
/// default height applies.
///
/// §2.3 gives the session's terminal 168 px and the editor's 230 px, so the role
/// belongs in the salt as well as the class — otherwise the two roles would
/// share one remembered height (research Pitfall 10).
pub(crate) fn terminal_panel_salt(
    class: LayoutClass,
    role: theme::TerminalRole,
) -> (&'static str, LayoutClass, theme::TerminalRole) {
    ("smutje-terminal-panel", class, role)
}

fn nonempty(value: &str) -> Option<String> {
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_owned())
}

#[cfg(test)]
mod tests {
    use chrono::Utc;
    use smutje_protocol::{
        EditorDiagnostic, Message, MessageId, MessageRole, Part, PartId, TextPosition, TextRange,
    };

    use super::*;
    use crate::{
        state::{Dialog, EditorTabState},
        ui::{fixtures, test_harness::Harness},
    };

    /// One message that paints a known string, so a route capture can prove the
    /// transcript survived a round trip.
    fn text_message(text: &str) -> Message {
        Message {
            id: MessageId::from_uuid(uuid::Uuid::from_u128(11)),
            session_id: SessionId::from_uuid(uuid::Uuid::from_u128(3)),
            role: MessageRole::Assistant,
            parts: vec![Part::Text {
                id: PartId::from_uuid(uuid::Uuid::from_u128(12)),
                text: text.to_owned(),
            }],
            author: None,
            created_at: Utc::now(),
        }
    }

    /// FOUND-01: every destination is a real screen that replaces the frame and
    /// none of them floats as a window or dialog (D-24, D-26).
    #[test]
    fn every_route_replaces_the_frame() {
        let root = egui::accesskit_root_id().accesskit_id();
        for (screen, signatures) in [
            (Screen::Projects, &["NO PROJECT SELECTED"][..]),
            (Screen::Session, &["No session is open."][..]),
            (Screen::Settings, &["SETTINGS", "Account & devices"][..]),
            (Screen::AgentChat, &["No session is open."][..]),
            (Screen::FirstRun, &["FIRST RUN"][..]),
        ] {
            let capture = Harness::render(
                &fixtures::empty(),
                screen,
                egui::vec2(1440.0, 900.0),
                theme::ThemeChoice::Dark,
            );
            // One is enough here: the text floor is FOUND-10's business and plan
            // 07 pins measured per-size minimums. The signature half is what
            // proves the route itself drew.
            capture.assert_drew(&format!("{screen:?} route"), 1, signatures);

            let tree = capture.tree.as_ref().expect("accesskit tree");
            for (id, node) in &tree.nodes {
                if id == &root {
                    // egui's own root node is built as `Role::Window`; skipping
                    // it is required, not cosmetic.
                    continue;
                }
                assert!(
                    !matches!(node.role(), egui::Role::Window | egui::Role::Dialog),
                    "{screen:?} route drew a floating {:?} node ({id:?})",
                    node.role()
                );
            }
        }
    }

    /// D-24 made executable: navigating away and back leaves the session, its
    /// stream and the composer draft untouched.
    #[test]
    fn the_session_route_keeps_the_stream_alive() {
        let mut app = fixtures::empty().app();
        app.selected_session = Some(SessionId::from_uuid(uuid::Uuid::from_u128(3)));
        app.session
            .messages
            .push(text_message("streamed reply survives"));
        app.composer = "half a thought".to_owned();

        let mut harness = Harness::new(egui::vec2(1440.0, 900.0), theme::ThemeChoice::Dark);

        app.router.go(Screen::Session);
        let first = harness.settle(|ui| app.frame_ui(ui));
        first.assert_drew("session route", 1, &["streamed reply survives"]);

        app.router.go(Screen::Settings);
        harness.settle(|ui| app.frame_ui(ui));

        app.router.go(Screen::Session);
        let second = harness.settle(|ui| app.frame_ui(ui));

        assert_eq!(
            app.session.messages.len(),
            1,
            "the session lost or gained a message across Settings"
        );
        assert_eq!(
            app.composer, "half a thought",
            "the composer draft did not survive the round trip"
        );
        second.assert_drew(
            "session route after Settings",
            1,
            &["streamed reply survives"],
        );
    }

    /// The reachability proof: selecting a session drives the same two calls the
    /// sidebar arm performs, and the route the user chose is the one drawn.
    #[test]
    fn selecting_a_session_opens_the_session_screen() {
        let mut app = fixtures::projects().app();
        let session = app.sessions[0].id;

        let capture =
            Harness::new(egui::vec2(1440.0, 900.0), theme::ThemeChoice::Dark).settle(|ui| {
                app.select_session(ui.ctx(), session);
                app.router.go(Screen::Session);
                app.frame_ui(ui);
            });

        assert_eq!(app.router.screen(), Screen::Session);
        capture.assert_drew(
            "session chosen from the sidebar",
            1,
            &["Fix sync push retries"],
        );

        // Projects: `select_project` early-returns on the already-selected
        // project, so clear the selection first to exercise the same path a
        // user's click takes.
        let project = app.sessions[0].project_id;
        app.selected_project = None;
        let capture =
            Harness::new(egui::vec2(1440.0, 900.0), theme::ThemeChoice::Dark).settle(|ui| {
                app.select_project(ui.ctx(), project);
                app.router.go(Screen::Projects);
                app.frame_ui(ui);
            });

        assert_eq!(app.router.screen(), Screen::Projects);
        capture.assert_drew("projects chosen from the sidebar", 1, &["code-galley"]);
    }

    /// UAT test 12: the CONVERSATIONS card's Open control opens the session,
    /// from a cold selection and from the already-selected repro.
    ///
    /// The second case is the repro the user reported. The project crumb keeps
    /// `selected_session` (D-24), so pressing Open for a session that is
    /// already selected changed no field at all while `select_session`
    /// early-returned before routing — "the button does not react to my click".
    /// Neither case performs the route the control is supposed to perform; the
    /// click is the whole input.
    #[test]
    fn the_conversation_open_button_opens_the_session() {
        let mut app = fixtures::projects().app();
        let session = app.sessions[0].id;
        let mut harness = Harness::new(egui::vec2(1440.0, 900.0), theme::ThemeChoice::Dark);

        let settled = harness.settle(|ui| app.frame_ui(ui));
        let open = settled
            .label_center("Open")
            .expect("the CONVERSATIONS card drew no Open control");
        harness.click(open, |ui| app.frame_ui(ui));

        assert_eq!(
            app.selected_session,
            Some(session),
            "the click must select the session"
        );
        assert_eq!(
            app.router.screen(),
            Screen::Session,
            "Open must open the session screen"
        );

        // The reported repro: go back to the project list the way the crumb
        // does — the route moves, `selected_session` stays (D-24) — and press
        // the same control again.
        app.router.go(Screen::Projects);
        let settled = harness.settle(|ui| app.frame_ui(ui));
        let open = settled
            .label_center("Open")
            .expect("the Open control vanished after routing back");
        harness.click(open, |ui| app.frame_ui(ui));

        assert_eq!(
            app.router.screen(),
            Screen::Session,
            "Open must reach a session that is already selected"
        );
    }

    /// Both palette rows navigate, at the dispatch rather than inside the
    /// selection methods.
    ///
    /// The project half is the same omission's twin: `select_project`
    /// early-returns on the already-selected project (it is also the reconcile
    /// path), so only a route call at this call site can satisfy it.
    #[test]
    fn opening_a_session_from_the_palette_navigates() {
        let mut app = fixtures::projects().app();
        let session = app.sessions[0].id;
        let project = app.sessions[0].project_id;
        let mut harness = Harness::new(egui::vec2(1440.0, 900.0), theme::ThemeChoice::Dark);

        harness.settle(|ui| {
            app.run_palette(ui.ctx(), PaletteActionKind::Session(session));
            app.frame_ui(ui);
        });
        assert_eq!(
            app.router.screen(),
            Screen::Session,
            "the palette's session row must open the session screen"
        );

        harness.settle(|ui| {
            app.run_palette(ui.ctx(), PaletteActionKind::Project(project));
            app.frame_ui(ui);
        });
        assert_eq!(
            app.router.screen(),
            Screen::Projects,
            "the palette's project row must open the project screen"
        );
    }

    /// The machine-checkable half of reachability: a destination with no palette
    /// row cannot be reached by a user (FOUND-01).
    #[test]
    fn the_palette_lists_every_destination() {
        let app = fixtures::empty().app();
        let actions = app.palette_actions();

        for label in ["Settings", "Agent chat", "First run"] {
            let action = actions
                .iter()
                .find(|action| action.label == label)
                .unwrap_or_else(|| {
                    panic!(
                        "the palette has no {label:?} row: {:?}",
                        actions.iter().map(|a| &a.label).collect::<Vec<_>>()
                    )
                });
            assert!(
                !action.hint.is_empty(),
                "{label:?} must carry a non-empty hint"
            );
        }
    }

    /// A palette row navigates to the destination it names, and lands on the
    /// route rather than opening a dialog.
    #[test]
    fn the_palette_navigates_to_its_screen() {
        let mut app = fixtures::empty().app();
        let ctx = egui::Context::default();

        app.run_palette(&ctx, PaletteActionKind::AgentChat);
        assert_eq!(app.router.screen(), Screen::AgentChat);
        assert_eq!(app.dialog, Dialog::None);

        app.run_palette(&ctx, PaletteActionKind::FirstRun);
        assert_eq!(app.router.screen(), Screen::FirstRun);

        app.run_palette(&ctx, PaletteActionKind::Settings);
        assert_eq!(app.router.screen(), Screen::Settings);
    }

    /// SESSION-05 / T-04-09: every `/` name the composer can advertise resolves
    /// to an action `run_palette` dispatches.
    ///
    /// A name with no kind is a lying suggestion — a control that advertises
    /// work it cannot do — which is the milestone's own out-of-scope rule. The
    /// slice-length guard keeps a later deletion of the table from making the
    /// loop vacuous.
    #[test]
    fn every_slash_command_has_a_dispatched_action() {
        let commands = slash_commands();
        assert!(
            commands.len() >= 8,
            "the slash table has {} entries, so this loop would check almost nothing",
            commands.len()
        );
        assert_eq!(
            commands.len(),
            SLASH_LABELS.len(),
            "every command needs exactly one palette label"
        );

        let mut names = std::collections::BTreeSet::new();
        for command in commands {
            assert!(
                names.insert(command.name),
                "duplicate slash command name {:?}",
                command.name
            );
            assert!(
                !command.name.starts_with('/'),
                "{:?} carries the sigil the popup supplies itself",
                command.name
            );
            assert!(
                !command.name.contains(char::is_whitespace),
                "{:?} is not one word",
                command.name
            );
            assert!(
                !command.hint.is_empty(),
                "{:?} has no hint to paint",
                command.name
            );

            let kind = slash_kind(command.name).unwrap_or_else(|| {
                panic!(
                    "{:?} is advertised by the composer but has no PaletteActionKind",
                    command.name
                )
            });
            assert!(
                !matches!(
                    kind,
                    PaletteActionKind::Project(_) | PaletteActionKind::Session(_)
                ),
                "{:?} maps to a project or session entry, not a client-local command",
                command.name
            );
        }

        // The dispatcher is real: one representative through `run_palette`
        // flips observable state, so `slash_kind` does not point at a stub.
        let mut app = fixtures::empty().app();
        let ctx = egui::Context::default();
        let before = app.left_open;
        app.run_palette(&ctx, PaletteActionKind::ToggleLeft);
        assert_ne!(
            app.left_open, before,
            "run_palette did not dispatch ToggleLeft, so it is not a dispatcher"
        );
    }

    /// D-25: empty scopes are dropped from the path, never replaced by a
    /// placeholder word. `fixtures::projects()` has a project selected and a
    /// session listed but not open, so the three cases are distinct.
    #[test]
    fn the_crumb_path_omits_empty_scopes() {
        let mut app = fixtures::empty().app();
        app.router.go(Screen::Settings);
        assert_eq!(
            app.crumb_labels(),
            vec!["smutje".to_owned(), "Settings".to_owned()]
        );
        assert!(
            !app.crumb_labels()
                .iter()
                .any(|label| label == "no project" || label == "no session"),
            "the path never carries a placeholder: {:?}",
            app.crumb_labels()
        );

        let mut app = fixtures::projects().app();
        app.router.go(Screen::Settings);
        assert_eq!(
            app.crumb_labels(),
            vec![
                "smutje".to_owned(),
                "code-galley".to_owned(),
                "Settings".to_owned()
            ],
            "a project but no open session is three labels"
        );

        // Select the session directly: this unit test needs no `Context`, and
        // task 1 already proves the user path that does the same.
        let session = app.sessions[0].id;
        app.selected_session = Some(session);
        assert_eq!(
            app.crumb_labels(),
            vec![
                "smutje".to_owned(),
                "code-galley".to_owned(),
                "Fix sync push retries".to_owned(),
                "Settings".to_owned()
            ],
            "an open session adds one label, not a placeholder"
        );
    }

    /// D-25 at the width where the retired 720 px literal dropped the leading
    /// crumbs: at 800 px the project crumb is still the way back.
    ///
    /// The target is unambiguous because [`Capture::label_center`] takes the
    /// **topmost** match: the sidebar's project row can carry the same label
    /// (plan 06), and both nodes navigate to Projects, so a plain "any node
    /// with this label" lookup would pass even if Compact had dropped the
    /// crumb. The top bar is the highest widget in the frame, so the node
    /// chosen here is the crumb.
    #[test]
    fn a_crumb_stays_clickable_at_compact_width() {
        let mut app = fixtures::projects().app();
        app.router.go(Screen::Settings);

        let mut harness = Harness::new(egui::vec2(800.0, 900.0), theme::ThemeChoice::Dark);
        let mut draw = |ui: &mut egui::Ui| app.frame_ui(ui);

        let settled = harness.settle(&mut draw);
        let pos = settled
            .label_center("code-galley")
            .expect("the project crumb is not in the tree at 800 px — Compact dropped it");

        harness.click(pos, &mut draw);

        assert_eq!(
            app.router.screen(),
            Screen::Projects,
            "clicking the project crumb at 800 px must return to Projects"
        );
    }

    /// D-29/D-30: the class — not a width literal, and not the shared chrome —
    /// is what decides which panels a frame mounts.
    ///
    /// Each case names a string **only its class can paint**: the sidebar's
    /// `PROJECTS` section and the context tab strip's `FILES` exist at Desktop
    /// and Compact, while the mobile tab bar's first label `Sessions` exists
    /// only at Phone. Asserting on `capture.texts` directly is deliberate —
    /// `assert_drew`'s count floor is plan 07's business and it refuses an
    /// empty signature list. The absence half is what catches research trap 12:
    /// a signature that lives in a panel the class hides.
    #[test]
    fn layout_class_drives_the_shell_at_each_breakpoint() {
        type Case = (
            egui::Vec2,
            &'static str,
            &'static str,
            &'static [&'static str],
            &'static [&'static str],
        );
        let cases: &[Case] = &[
            (
                egui::vec2(1440.0, 900.0),
                "1440×900",
                "Desktop",
                &["PROJECTS", "FILES"],
                &["Sessions"],
            ),
            (
                egui::vec2(899.0, 900.0),
                "899×900",
                "Compact",
                &["PROJECTS", "FILES"],
                &["Sessions"],
            ),
            (
                egui::vec2(390.0, 844.0),
                "390×844",
                "Phone",
                &["Sessions"],
                &["PROJECTS", "FILES"],
            ),
        ];

        for (size, label, class, present, absent) in cases {
            let capture = Harness::render(
                &fixtures::empty(),
                Screen::Projects,
                *size,
                theme::ThemeChoice::Dark,
            );
            for signature in *present {
                assert!(
                    capture.texts.iter().any(|text| text.contains(signature)),
                    "{label} ({class}): {signature:?} is absent, so this frame did not \
                     draw the shell {class} mounts: {:?}",
                    capture.texts
                );
            }
            for signature in *absent {
                assert!(
                    !capture.texts.iter().any(|text| text.contains(signature)),
                    "{label} ({class}): {signature:?} is present, so a panel {class} must \
                     not mount was drawn: {:?}",
                    capture.texts
                );
            }
        }
    }

    /// D-29/D-31: the compact strip mounts with the panel closed, and opening
    /// the overlay paints the panel body.
    ///
    /// The Nyquist closer for the two decisions: a strip that mounts but opens
    /// nothing fails the second assertion, and a first compact frame that
    /// floats the panel fails the first. `diff_panel` paints `Working-copy
    /// diff` through `primitives::section_label`, which uppercases.
    #[test]
    fn the_compact_strip_opens_the_panel_as_an_overlay() {
        let mut app = fixtures::empty().app();
        app.context_overlay_open = false;
        app.right_tab = ContextTab::Diff;

        let mut harness = Harness::new(egui::vec2(899.0, 900.0), theme::ThemeChoice::Dark);

        let closed = harness.settle(|ui| app.frame_ui(ui));
        assert!(
            !closed
                .texts
                .iter()
                .any(|text| text.contains("WORKING-COPY DIFF")),
            "899×900 (Compact) with context_overlay_open = false must not float the \
             panel body; the first compact frame starts collapsed: {:?}",
            closed.texts
        );

        app.context_overlay_open = true;
        let opened = harness.settle(|ui| app.frame_ui(ui));
        assert!(
            opened
                .texts
                .iter()
                .any(|text| text.contains("WORKING-COPY DIFF")),
            "899×900 (Compact) with context_overlay_open = true must paint the context \
             panel as an overlay, so nothing between 720 and 900 px is unreachable: {:?}",
            opened.texts
        );
    }

    /// FOUND-02's boundary proved on a rendered frame, not only on the pure
    /// function: the two sides of 600 mount different shells.
    #[test]
    fn a_phone_frame_is_not_a_desktop_frame() {
        for (width, phone) in [(599.0, true), (600.0, false)] {
            let class = if phone { "Phone" } else { "Compact" };
            let capture = Harness::render(
                &fixtures::empty(),
                Screen::Projects,
                egui::vec2(width, 844.0),
                theme::ThemeChoice::Dark,
            );
            let drew_mobile_bar = capture.texts.iter().any(|text| text.contains("Sessions"));
            assert_eq!(
                drew_mobile_bar,
                phone,
                "{width} px must resolve to {class}, so the mobile tab bar must be \
                 {} at this width: {:?}",
                if phone { "mounted" } else { "absent" },
                capture.texts
            );
        }
    }

    /// SESSION-08: a panel's identity carries the device class, and the
    /// terminal's also carries its role.
    ///
    /// `Id::unique` rather than the deprecated `Id::new`: the gate compiles this
    /// module with `-D warnings`, and it hashes with fixed seeds, so the
    /// comparison is stable across runs. The same-arguments assertions are what
    /// stop a counter (or any non-deterministic source) standing in for a salt.
    #[test]
    fn the_panel_salts_differ_per_class_and_role() {
        let desktop = egui::Id::unique(right_panel_salt(LayoutClass::Desktop));
        let compact = egui::Id::unique(right_panel_salt(LayoutClass::Compact));
        assert_eq!(
            desktop,
            egui::Id::unique(right_panel_salt(LayoutClass::Desktop)),
            "the right panel's salt must be stable for one class"
        );
        assert_ne!(
            desktop, compact,
            "the right panel's id must carry the device class, or one class's \
             drag would decide another's size"
        );

        let session = egui::Id::unique(terminal_panel_salt(
            LayoutClass::Desktop,
            theme::TerminalRole::Session,
        ));
        let editor = egui::Id::unique(terminal_panel_salt(
            LayoutClass::Desktop,
            theme::TerminalRole::Editor,
        ));
        assert_eq!(
            session,
            egui::Id::unique(terminal_panel_salt(
                LayoutClass::Desktop,
                theme::TerminalRole::Session,
            )),
            "the terminal panel's salt must be stable for one class and role"
        );
        assert_ne!(
            session, editor,
            "the terminal panel's id must carry the role, or the editor's 230 px \
             would be rememberable as the session's height"
        );
        assert_ne!(
            session,
            egui::Id::unique(terminal_panel_salt(
                LayoutClass::Compact,
                theme::TerminalRole::Session,
            )),
            "the terminal panel's id must carry the device class too"
        );
    }

    /// The eviction runs exactly once: a `PanelState` inserted after the first
    /// frame survives the second.
    ///
    /// Asserting `panels_seeded` alone would prove only that a flag was set, so
    /// this reaches the same context data the eviction clears: a state written
    /// under a salted id after the first pass is still there after the second.
    #[test]
    fn a_second_frame_does_not_reseed() {
        let mut app = fixtures::empty().app();
        let ctx = egui::Context::default();
        let probe = std::cell::Cell::new(None);
        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            app.evict_panel_states(ui);
            app.panels_seeded = true;
            let id = ui.scope_id().with(terminal_panel_salt(
                LayoutClass::Desktop,
                theme::TerminalRole::Editor,
            ));
            ui.ctx().data_mut(|data| {
                data.insert_persisted(
                    id,
                    egui::PanelState {
                        outer_rect: egui::Rect::from_min_size(
                            egui::Pos2::ZERO,
                            egui::vec2(10.0, 10.0),
                        ),
                    },
                );
            });
            probe.set(Some(id));
        });
        output.textures_delta.clear();
        let id = probe.get().expect("the first pass ran");

        let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
            if !app.panels_seeded {
                app.evict_panel_states(ui);
                app.panels_seeded = true;
            }
        });
        output.textures_delta.clear();

        let kept = ctx.data_mut(|data| data.get_persisted::<egui::PanelState>(id));
        assert!(
            kept.is_some(),
            "the second frame evicted a PanelState — the seeding path must run \
             once, or a drag later in the run would be undone on the next frame"
        );
    }

    /// T-04-21: a frame clamped by the window is not a choice, so a click
    /// anywhere must not save it.
    ///
    /// 900 px is Desktop but leaves only 668 px beside the 232 px sidebar, so
    /// egui shrinks the stored 760 px context panel below the width `Persisted`
    /// holds. The old global `pointer.any_down()` gate persisted that clamp on
    /// the next press anywhere; only the panel's own splitter may write now, and
    /// the click below is not on it (T2 of 04-16). The splitter assertion is the
    /// premise, not the result: if the frame were not clamped the click would
    /// prove nothing.
    #[test]
    fn a_click_on_a_clamped_panel_does_not_overwrite_the_stored_width() {
        let size = egui::vec2(900.0, 900.0);
        let mut app = fixtures::empty().app();
        app.persisted.panels.desktop.right = 760.0;
        let mut harness = Harness::new(size, theme::ThemeChoice::Dark);

        let clamped = harness.settle(|ui| app.frame_ui(ui));
        let tree = clamped.tree.as_ref().expect("AccessKit tree");
        let splitters: Vec<f32> = tree
            .nodes
            .iter()
            .filter(|(_, node)| node.role() == egui::Role::Splitter)
            .filter_map(|(_, node)| node.bounds())
            .map(|bounds| bounds.x0 as f32)
            .collect();
        assert!(
            !splitters.is_empty(),
            "the resizable panels registered no resize handle: {:?}",
            clamped.texts
        );
        let leftmost = splitters.iter().copied().fold(f32::INFINITY, f32::min);
        assert!(
            leftmost > 200.0,
            "the 900 px window did not clamp the 760 px context panel (its edge is \
             at x={leftmost:.1}), so a click here would prove nothing: {splitters:?}"
        );

        harness.click(egui::pos2(size.x * 0.5, size.y * 0.5), |ui| {
            app.frame_ui(ui)
        });

        let stored = app.persisted.panels(LayoutClass::Desktop).right;
        assert!(
            (stored - 760.0).abs() < 0.001,
            "a click anywhere in the app persisted the width the window clamped \
             ({stored:.1}), not the 760 the user chose"
        );
    }

    /// SESSION-08: a collapse is a per-class preference, not a constant.
    ///
    /// The toggle goes through the shipped control path
    /// (`run_top_bar_button`), so this fails if the write-through is dropped
    /// from the button rather than only from a helper. The Compact assertion is
    /// the half that proves the write is keyed on the class in force.
    #[test]
    fn collapsing_the_terminal_is_remembered_per_class() {
        let mut app = fixtures::empty().app();
        let ctx = egui::Context::default();
        let index = app
            .top_bar_buttons(LayoutClass::Desktop)
            .iter()
            .position(|button| button.label == "TERM")
            .expect("the desktop bar offers TERM");

        app.run_top_bar_button(&ctx, index, LayoutClass::Desktop);

        assert!(app.terminal.open, "the TERM toggle must open the panel");
        assert!(
            app.persisted.panels(LayoutClass::Desktop).terminal_open,
            "the toggle must write through to the class in force"
        );
        assert!(
            !app.persisted.panels(LayoutClass::Compact).terminal_open,
            "a Desktop toggle must not touch Compact's preference"
        );
        assert!(
            app.dirty_persist,
            "the write-through must mark the blob dirty, or it never reaches disk"
        );
    }

    /// T-04-21: a clamped frame is never written back, even when a click lands
    /// anywhere in the window.
    ///
    /// At 900×900 the class is Desktop and the stored right width is 760, but
    /// the 232 px sidebar leaves only 668 for the panel, so the frame's observed
    /// width is clamped. The old gate was `pointer.any_down()` anywhere, so this
    /// click would have stored 668; the gate is the panel's own resize handle,
    /// so the value stays 760.
    #[test]
    fn a_click_does_not_persist_a_clamped_panel_width() {
        let mut app = fixtures::mid_stream().app();
        app.persisted.panels.desktop.right = 760.0;
        app.right_open = true;
        app.router.go(Screen::Session);

        let mut harness = Harness::new(egui::vec2(900.0, 900.0), theme::ThemeChoice::Dark);
        let settled = harness.settle(|ui| app.frame_ui(ui));
        settled.assert_drew("clamped right panel", 1, &["FILES"]);
        assert_eq!(
            app.persisted.panels(LayoutClass::Desktop).right,
            760.0,
            "settling a clamped frame must not write a size"
        );

        // One click anywhere in the window: the press frame is the one the old
        // `pointer.any_down()` gate ran on.
        harness.click(egui::pos2(450.0, 450.0), |ui| app.frame_ui(ui));

        assert_eq!(
            app.persisted.panels(LayoutClass::Desktop).right,
            760.0,
            "a click must not persist the width the window clamped the panel to"
        );
    }

    /// The first frame takes both open flags from `Persisted`.
    ///
    /// A frame test cannot see this without a restart (it renders one app), so
    /// the assertion is on the state the first `frame_ui` leaves behind: the
    /// blob says collapsed, and the shell that seeded from it does too.
    #[test]
    fn the_initial_state_reads_the_blob() {
        let mut app = fixtures::empty().app();
        app.persisted.panels.desktop.right_open = false;
        app.persisted.panels.desktop.terminal_open = true;
        assert!(app.right_open, "the shipped default starts open");
        assert!(!app.terminal.open, "the shipped default starts closed");

        let ctx = egui::Context::default();
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(1440.0, 900.0),
                )),
                ..Default::default()
            },
            |ui| app.frame_ui(ui),
        );
        output.textures_delta.clear();

        assert!(
            app.panels_seeded,
            "1440×900 is Desktop, so the seeding path must have run"
        );
        assert!(
            !app.right_open,
            "the first frame must take the context panel's state from Persisted"
        );
        assert!(
            app.terminal.open,
            "the first frame must take the terminal's state from Persisted"
        );
    }

    /// One diagnostic, so the aggregation tests read as data rather than
    /// constructor noise.
    fn diagnostic(
        path: &str,
        line: u32,
        severity: smutje_protocol::EditorSeverity,
        message: &str,
    ) -> EditorDiagnostic {
        EditorDiagnostic {
            path: path.to_owned(),
            range: TextRange {
                start: TextPosition { line, character: 0 },
                end: TextPosition { line, character: 4 },
            },
            severity,
            message: message.to_owned(),
            source: None,
            code: None,
        }
    }

    /// SESSION-08: the Problems list covers every open tab and orders errors
    /// ahead of warnings.
    ///
    /// Two files with different severities: the ordering assertion is what
    /// fails if the aggregation forgets `severity_rank` and returns the
    /// HashMap's arbitrary order.
    #[test]
    fn problems_rows_aggregate_open_tabs() {
        let mut tabs = std::collections::HashMap::new();
        let mut warning_tab = EditorTabState::new("src/b.rs".to_owned(), String::new());
        warning_tab.diagnostics.push(diagnostic(
            "src/b.rs",
            4,
            EditorSeverity::Warning,
            "unused import",
        ));
        let mut error_tab = EditorTabState::new("src/a.rs".to_owned(), String::new());
        error_tab.diagnostics.push(diagnostic(
            "src/a.rs",
            11,
            EditorSeverity::Error,
            "mismatched types",
        ));
        tabs.insert("src/b.rs".to_owned(), warning_tab);
        tabs.insert("src/a.rs".to_owned(), error_tab);

        let rows = ClientApp::problems_rows(&tabs);

        assert_eq!(rows.len(), 2, "every open tab's diagnostics must be listed");
        assert_eq!(
            rows[0].path, "src/a.rs",
            "an error must sort ahead of a warning"
        );
        assert_eq!(rows[0].severity, EditorSeverity::Error);
        assert_eq!(rows[0].line, 12, "the list is 1-based, as a reader counts");
        assert_eq!(rows[0].message, "mismatched types");
        assert_eq!(rows[1].path, "src/b.rs");
    }

    /// No open tabs means an empty list, not a fabricated row.
    #[test]
    fn an_empty_tab_set_has_no_rows() {
        let tabs = std::collections::HashMap::new();
        assert!(
            ClientApp::problems_rows(&tabs).is_empty(),
            "a client with no open tabs has no diagnostics to report"
        );
    }
}
