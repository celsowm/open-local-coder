use std::fs;
use std::path::PathBuf;

use iced::widget::{
    button, column, container, row, scrollable, text, text_editor, text_input, Column, Row,
};
use iced::{Element, Length, Subscription};

use crate::editor::DocumentTab;
use crate::git_panel::{self, GitPanelState};
use crate::lsp_client::{self, LspPanelState, RustAnalyzerClient};
use crate::palette::{self, CommandId};
use crate::terminal_pty::TerminalState;
use crate::theme;
use crate::workspace;
use crate::editor::EditorPane;
use crate::components::explorer::Explorer;
use crate::components::editor_manager::EditorManager;
use crate::components::git_ui::GitUI;



#[derive(Debug, Clone)]
pub enum Message {
    WorkspaceInputChanged(String),
    LoadWorkspace,
    ReloadWorkspace,
    ExplorerFilterChanged(String),
    OpenFile(PathBuf),
    NewTab,
    SaveFocused,
    ActivateTab(usize),
    CloseTab(usize),
    FocusPane(EditorPane),
    ToggleSplit,
    WidenPrimary,
    WidenSecondary,
    ToggleExplorer,
    ToggleInspector,
    ToggleTerminal,
    FindQueryChanged(String),
    FindNext,
    FindPrevious,
    EditorAction(EditorPane, text_editor::Action),
    TogglePalette,
    ClosePalette,
    PaletteQueryChanged(String),
    RunFirstPaletteCommand,
    ExecutePaletteCommand(CommandId),
    TerminalInputChanged(String),
    RunTerminalCommand,
    ClearTerminal,
    RestartTerminal,
    ConnectLsp,
    DisconnectLsp,
    HoverAtCursor,
    DefinitionAtCursor,
    RefreshLspDiagnostics,
    RefreshGit,
    GitCommitMessageChanged(String),
    GitBranchInputChanged(String),
    StageAllGit,
    UnstageAllGit,
    CommitGit,
    CheckoutGitBranch,
    CreateGitBranch,
    StageFocusedGit,
    UnstageFocusedGit,
    DiscardFocusedGit,
    PreviewMergeGit,
    PreviewRebaseGit,
    OpenGitItem(PathBuf),
    SelectStash(usize),
    GitStashMessageChanged(String),
    GitCherryPickChanged(String),
    StashSave,
    StashPop,
    StashApply,
    StashDrop,
    CherryPick,
    OpenGitConflict(PathBuf),
}

pub use crate::components::editor_manager::SearchDirection;



pub struct ForgeCode {
    workspace_root: PathBuf,
    workspace_input: String,
    explorer: Explorer,
    editors: EditorManager,
    terminal: TerminalState,
    lsp_panel: LspPanelState,
    lsp_client: Option<RustAnalyzerClient>,
    cargo_fallback: Vec<String>,
    git_service: Box<dyn crate::git_panel::GitService>,
    git_panel: GitPanelState,
    git_ui: GitUI,
    status: String,
    inspector_visible: bool,
    terminal_open: bool,
    palette_open: bool,
    palette_query: String,
}

impl Default for ForgeCode {
    fn default() -> Self {
        let workspace_root = crate::workspace::default_root();
        let workspace_input = workspace_root.display().to_string();
        let _workspace_entries = crate::workspace::scan_workspace(&workspace_root, 6, 1000);
        let git_service: Box<dyn crate::git_panel::GitService> = Box::new(crate::git_panel::RealGitService);
        let git_panel = git_service.inspect(&workspace_root, None);

        Self {
            workspace_root: workspace_root.clone(),
            workspace_input,
            explorer: Explorer::new(&workspace_root),
            editors: EditorManager::new(),
            terminal: TerminalState::default(),
            lsp_panel: LspPanelState::default(),
            lsp_client: None,
            cargo_fallback: Vec::new(),
            git_service,
            git_panel,
            git_ui: GitUI::new(),
            status: "Ready".to_string(),
            inspector_visible: true,
            terminal_open: true,
            palette_open: false,
            palette_query: String::new(),
        }
    }
}

pub fn update(state: &mut ForgeCode, message: Message) {
    state.update(message);
}

pub fn view(state: &ForgeCode) -> Element<'_, Message> {
    state.view()
}

pub fn subscription(_state: &ForgeCode) -> Subscription<Message> {
    Subscription::none()
}

impl ForgeCode {
    fn update(&mut self, message: Message) {
        match message {
            Message::WorkspaceInputChanged(value) => self.workspace_input = value,
            Message::LoadWorkspace => {
                let candidate = PathBuf::from(self.workspace_input.trim());
                if candidate.is_dir() {
                    self.workspace_root = candidate;
                    self.reload_workspace();
                    self.cargo_fallback = workspace::cargo_check_lines(&self.workspace_root, 12);
                    self.refresh_git();
                    self.status = format!("Loaded workspace: {}", self.workspace_root.display());
                    self.terminal.restart(&self.workspace_root);
                } else {
                    self.status = "That path is not a directory.".to_string();
                }
            }
            Message::ReloadWorkspace => {
                self.reload_workspace();
                self.refresh_git();
                self.status = format!("Reloaded workspace: {}", self.workspace_root.display());
            }
            Message::ExplorerFilterChanged(value) => self.explorer.filter = value,
            Message::OpenFile(path) => self.open_file(path),
            Message::NewTab => self.new_tab(),
            Message::SaveFocused => self.save_focused(),
            Message::ActivateTab(index) => {
                self.assign_focused_tab(index);
                self.refresh_git();
                if let Some(tab) = self.editors.tabs.get(index) {
                    self.status = format!(
                        "Assigned {} to the {} pane.",
                        tab.title,
                        self.editors.focused_pane.label()
                    );
                }
            }
            Message::CloseTab(index) => self.close_tab(index),
            Message::FocusPane(pane) => {
                self.editors.focused_pane = if pane == EditorPane::Secondary && !self.editors.split_open {
                    EditorPane::Primary
                } else {
                    pane
                };

                self.refresh_git();
                self.status = format!("Focused {} pane.", self.editors.focused_pane.label());
            }
            Message::ToggleSplit => {
                self.editors.split_open = !self.editors.split_open;
                if self.editors.split_open {
                    if self.editors.secondary_tab.is_none() {
                        self.editors.secondary_tab = self.editors.primary_tab;
                    }
                    self.status = "Split editor opened.".to_string();
                } else {
                    self.editors.focused_pane = EditorPane::Primary;
                    self.status = "Split editor closed.".to_string();
                }
            }
            Message::WidenPrimary => {
                self.editors.primary_weight = (self.editors.primary_weight + 1).min(9);
                self.editors.secondary_weight = self.editors.secondary_weight.saturating_sub(1).max(1);
                self.status = format!(
                    "Split ratio: {}:{}",
                    self.editors.primary_weight, self.editors.secondary_weight
                );
            }
            Message::WidenSecondary => {
                self.editors.secondary_weight = (self.editors.secondary_weight + 1).min(9);
                self.editors.primary_weight = self.editors.primary_weight.saturating_sub(1).max(1);
                self.status = format!(
                    "Split ratio: {}:{}",
                    self.editors.primary_weight, self.editors.secondary_weight
                );
            }
            Message::ToggleExplorer => {
                self.explorer.visible = !self.explorer.visible;
                self.status = if self.explorer.visible {
                    "Explorer opened.".into()
                } else {
                    "Explorer hidden.".into()
                };
            }
            Message::ToggleInspector => {
                self.inspector_visible = !self.inspector_visible;
                self.status = if self.inspector_visible {
                    "Inspector opened.".into()
                } else {
                    "Inspector hidden.".into()
                };
            }
            Message::ToggleTerminal => {
                self.terminal_open = !self.terminal_open;
                self.status = if self.terminal_open {
                    "Terminal opened.".into()
                } else {
                    "Terminal hidden.".into()
                };
            }
            Message::FindQueryChanged(value) => {
                self.editors.find_query = value;
                if self.editors.find_query.trim().is_empty() {
                    self.editors.find_index = 0;
                    self.status = "Search cleared.".into();
                } else {
                    let last = self
                        .focused_tab()
                        .map(|tab| tab.search_hits(&self.editors.find_query).len().saturating_sub(1))
                        .unwrap_or(0);
                    self.editors.find_index = last;
                    self.status = self.editors.move_search(SearchDirection::Forward);
                }
            }
            Message::FindNext => self.status = self.editors.move_search(SearchDirection::Forward),
            Message::FindPrevious => self.status = self.editors.move_search(SearchDirection::Backward),
            Message::EditorAction(pane, action) => {
                if let Some(index) = self.editors.tab_index_for_pane(pane) {
                    if let Some(tab) = self.editors.tabs.get_mut(index) {
                        tab.content.perform(action);
                        tab.dirty = true;
                        tab.refresh_analysis();
                    }

                    self.editors.focused_pane = if pane == EditorPane::Secondary && !self.editors.split_open {
                        EditorPane::Primary
                    } else {
                        pane
                    };

                    self.editors.update_search_status();
                    self.refresh_live_diagnostics();
                    self.refresh_git();
                }
            }
            Message::TogglePalette => {
                self.palette_open = !self.palette_open;
                if self.palette_open {
                    self.palette_query.clear();
                }
                self.status = if self.palette_open {
                    "Command palette opened.".into()
                } else {
                    "Command palette closed.".into()
                };
            }
            Message::ClosePalette => {
                self.palette_open = false;
                self.status = "Command palette closed.".into();
            }
            Message::PaletteQueryChanged(value) => self.palette_query = value,
            Message::RunFirstPaletteCommand => {
                let matches = self.palette_matches();
                if let Some(command) = matches.first() {
                    let id = command.id;
                    self.execute_command(id);
                    self.palette_open = false;
                    self.palette_query.clear();
                } else {
                    self.status = "No command matched the palette query.".into();
                }
            }
            Message::ExecutePaletteCommand(id) => {
                self.execute_command(id);
                self.palette_open = false;
                self.palette_query.clear();
            }
            Message::TerminalInputChanged(value) => self.terminal.set_input(value),
            Message::RunTerminalCommand => {
                self.terminal.run_current(&self.workspace_root);
                self.status = "PTY command sent.".into();
                self.reload_workspace();
                self.refresh_git();
            }
            Message::ClearTerminal => {
                self.terminal.clear();
                self.status = "Terminal output cleared.".into();
            }
            Message::RestartTerminal => {
                self.terminal.restart(&self.workspace_root);
                self.status = "PTY terminal restarted.".into();
            }
            Message::ConnectLsp => self.connect_lsp(),
            Message::DisconnectLsp => self.disconnect_lsp(),
            Message::HoverAtCursor => self.hover_at_cursor(),
            Message::DefinitionAtCursor => self.definition_at_cursor(),
            Message::RefreshLspDiagnostics => self.refresh_live_diagnostics(),
            Message::RefreshGit => {
                self.refresh_git();
                self.status = "Git status refreshed.".into();
            }
            Message::GitCommitMessageChanged(value) => self.git_ui.commit_message = value,
            Message::GitBranchInputChanged(value) => self.git_ui.branch_input = value,
            Message::StageAllGit => self.stage_all_git(),
            Message::UnstageAllGit => self.unstage_all_git(),
            Message::CommitGit => self.commit_git(),
            Message::CheckoutGitBranch => self.checkout_git_branch(),
            Message::CreateGitBranch => self.create_git_branch(),
            Message::StageFocusedGit => self.stage_focused_git(),
            Message::UnstageFocusedGit => self.unstage_focused_git(),
            Message::DiscardFocusedGit => self.discard_focused_git(),
            Message::PreviewMergeGit => self.preview_merge_git(),
            Message::PreviewRebaseGit => self.preview_rebase_git(),
            Message::OpenGitItem(path) => {
                self.git_ui.selected_path = Some(path.clone());
                self.open_file(path);
                self.refresh_git();
            }
            Message::OpenGitConflict(path) => {
                self.git_ui.selected_path = Some(path.clone());
                self.open_file(path.clone());
                // If it's inside repo, derive relative for conflict viewer.
                if let Some(repo_root) = self.git_panel.repo_root.clone() {
                    if let Ok(rel) = path.strip_prefix(&repo_root) {
                        self.git_ui.conflict_preview =
                            git_panel::conflict_preview(&self.workspace_root, rel, 120);
                    }
                }
                self.refresh_git();
            }
            Message::SelectStash(index) => {
                self.git_ui.selected_stash = Some(index);
                self.status = format!("Selected stash@{{{index}}}.");
            }
            Message::GitStashMessageChanged(value) => self.git_ui.stash_message = value,
            Message::GitCherryPickChanged(value) => self.git_ui.cherry_pick = value,
            Message::StashSave => self.stash_save_git(),
            Message::StashPop => self.stash_pop_git(),
            Message::StashApply => self.stash_apply_git(),
            Message::StashDrop => self.stash_drop_git(),
            Message::CherryPick => self.cherry_pick_git(),
        }
    }

    fn view(&self) -> Element<'_, Message> {
        // ── Row 1: File / Edit / Split / LSP actions ──────────────────────────
        let toolbar_row1 = row![
            button("✦ New").on_press(Message::NewTab).style(theme::toolbar_button_style),
            button("💾 Save").on_press(Message::SaveFocused).style(theme::accent_button_style),
            button("⟳ Reload").on_press(Message::ReloadWorkspace).style(theme::toolbar_button_style),
            button("⊟ Split").on_press(Message::ToggleSplit).style(theme::toolbar_button_style),
            button("◀").on_press(Message::WidenPrimary).style(theme::toolbar_button_style),
            button("▶").on_press(Message::WidenSecondary).style(theme::toolbar_button_style),
            button("⌘ Palette").on_press(Message::TogglePalette).style(theme::toolbar_button_style),
            text_input("Workspace path…", &self.workspace_input)
                .on_input(Message::WorkspaceInputChanged)
                .padding(6)
                .style(theme::text_input_style)
                .width(Length::Fill),
            button("Load").on_press(Message::LoadWorkspace).style(theme::accent_button_style),
        ]
        .spacing(6)
        .padding([6, 10]);

        // ── Row 2: Git / LSP / Search / View toggles ──────────────────────────
        let toolbar_row2 = row![
            text_input("🔍 Find in file…", &self.editors.find_query)
                .on_input(Message::FindQueryChanged)
                .padding(6)
                .style(theme::text_input_style)
                .width(Length::FillPortion(3)),
            button("↑ Prev").on_press(Message::FindPrevious).style(theme::toolbar_button_style),
            button("↓ Next").on_press(Message::FindNext).style(theme::toolbar_button_style),
            text_input("Filter files…", &self.explorer.filter)
                .on_input(Message::ExplorerFilterChanged)
                .padding(6)
                .style(theme::text_input_style)
                .width(Length::FillPortion(2)),
            button(if self.explorer.visible { "⬤ Explorer" } else { "○ Explorer" })
                .on_press(Message::ToggleExplorer)
                .style(theme::toolbar_button_style),
            button(if self.inspector_visible { "⬤ Inspector" } else { "○ Inspector" })
                .on_press(Message::ToggleInspector)
                .style(theme::toolbar_button_style),
            button(if self.terminal_open { "⬤ Terminal" } else { "○ Terminal" })
                .on_press(Message::ToggleTerminal)
                .style(theme::toolbar_button_style),
            button("⎇ Git").on_press(Message::RefreshGit).style(theme::toolbar_button_style),
            button("Stage All").on_press(Message::StageAllGit).style(theme::toolbar_button_style),
            button("Commit").on_press(Message::CommitGit).style(theme::accent_button_style),
            button("LSP").on_press(Message::ConnectLsp).style(theme::toolbar_button_style),
            button("Hover").on_press(Message::HoverAtCursor).style(theme::toolbar_button_style),
            button("Def").on_press(Message::DefinitionAtCursor).style(theme::toolbar_button_style),
        ]
        .spacing(6)
        .padding([4, 10]);

        let top_bar = container(
            column![toolbar_row1, toolbar_row2].spacing(2)
        )
        .style(theme::toolbar_style)
        .width(Length::Fill);

        // ── Content columns ───────────────────────────────────────────────────
        let mut content_row = Row::new().spacing(0).height(Length::Fill);

        if self.explorer.visible {
            content_row = content_row.push(self.explorer.view());
        }

        content_row = content_row.push(self.editors.view());

        if self.inspector_visible {
            content_row = content_row.push(self.inspector_view());
        }

        let terminal_panel = if self.terminal_open {
            self.terminal_view()
        } else {
            container(text("")).height(Length::Shrink).into()
        };

        let palette_panel = if self.palette_open {
            self.palette_view()
        } else {
            container(text("")).height(Length::Shrink).into()
        };

        // ── Status bar ────────────────────────────────────────────────────────
        let lsp_label = if self.lsp_panel.connected { "● LSP" } else { "○ LSP" };
        let branch_label = if self.git_panel.repo_found {
            format!("⎇ {}", self.git_panel.branch_name)
        } else {
            "no git".to_string()
        };
        let status_bar = container(
            row![
                text(branch_label).size(13),
                text("  │  ").size(13),
                text(lsp_label).size(13),
                text("  │  ").size(13),
                text(self.editors.active_status_label(self.git_panel.repo_found, &self.git_panel.branch_name)).size(13),
                text("  │  ").size(13),
                text(self.editors.find_status_text()).size(13),
                text("  │  ").size(13),
                text(&self.status).size(13),
            ]
            .spacing(0)
        )
        .padding([5, 12])
        .style(theme::status_bar_style)
        .width(Length::Fill);

        container(
            column![
                top_bar,
                palette_panel,
                content_row,
                terminal_panel,
                status_bar
            ]
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::app_background_style)
        .into()
    }



    fn inspector_view(&self) -> Element<'_, Message> {
        // ── section header row helper ─────────────────────────────────────────
        fn sec(label: &str) -> iced::widget::Container<'_, Message> {
            container(text(label.to_string()).size(10))
                .padding([3, 8])
                .style(theme::panel_header_style)
                .width(Length::Fill)
        }

        let mut panel = Column::new().spacing(6);

        // ── Document info ────────────────────────────────────────────────────
        if let Some(tab) = self.focused_tab() {
            panel = panel.push(
                text(format!(
                    "{} · {} · {} nodes · depth {}",
                    tab.analysis.language_label,
                    tab.cursor_label(),
                    tab.analysis.node_count,
                    tab.analysis.tree_depth
                )).size(13)
            );

            panel = panel.push(sec("OUTLINE"));
            if tab.analysis.symbols.is_empty() {
                panel = panel.push(text("No symbols found.").size(13));
            } else {
                for symbol in &tab.analysis.symbols {
                    let indent = "  ".repeat(symbol.depth);
                    panel = panel.push(
                        text(format!("{indent}{}  (L{})", symbol.label, symbol.line)).size(13),
                    );
                }
            }

            panel = panel.push(sec("PARSE DIAGNOSTICS"));
            if tab.analysis.diagnostics.is_empty() {
                for hint in &tab.analysis.hints {
                    panel = panel.push(text(format!("✓ {hint}")).size(13));
                }
            } else {
                for diag in &tab.analysis.diagnostics {
                    panel = panel.push(text(format!("• {diag}")).size(13));
                }
            }
        } else {
            panel = panel.push(text("No active document.").size(13));
        }

        // ── LSP ──────────────────────────────────────────────────────────────
        panel = panel.push(sec("LSP"));
        let lsp_state = if self.lsp_panel.connected { "● Connected" } else { "○ Offline" };
        let lsp_server = if self.lsp_panel.server_label.is_empty() {
            "rust-analyzer"
        } else {
            &self.lsp_panel.server_label
        };
        panel = panel.push(text(format!("{lsp_state}: {lsp_server}")).size(13));
        panel = panel.push(
            row![
                button("Connect").on_press(Message::ConnectLsp).style(theme::accent_button_style),
                button("Disconn.").on_press(Message::DisconnectLsp).style(theme::toolbar_button_style),
                button("Diag").on_press(Message::RefreshLspDiagnostics).style(theme::toolbar_button_style),
            ]
            .spacing(4)
        );

        for note in &self.lsp_panel.notes {
            panel = panel.push(text(format!("• {note}")).size(13));
        }

        panel = panel.push(sec("LSP DIAGNOSTICS"));
        if self.lsp_panel.diagnostics.is_empty() {
            panel = panel.push(text("No LSP diagnostics captured yet.").size(13));
        } else {
            for item in &self.lsp_panel.diagnostics {
                panel = panel.push(text(format!("• {item}")).size(13));
            }
        }

        panel = panel.push(sec("HOVER / DEFINITION"));
        panel = panel.push(text(
            self.lsp_panel
                .hover_preview
                .clone()
                .unwrap_or_else(|| "No hover result.".to_string()),
        ).size(13));
        panel = panel.push(text(
            self.lsp_panel
                .definition_preview
                .clone()
                .unwrap_or_else(|| "No definition result.".to_string()),
        ).size(13));

        panel = panel.push(sec("CARGO CHECK"));
        if self.cargo_fallback.is_empty() {
            panel = panel.push(text("No cargo output.").size(13));
        }
        for line in &self.cargo_fallback {
            panel = panel.push(text(format!("• {line}")).size(13));
        }

        // ── Git ──────────────────────────────────────────────────────────────
        panel = panel.push(self.git_ui.view_inspector_section(&self.git_panel));

        let insp_header = container(
            text("INSPECTOR").size(11)
        )
        .padding([4, 10])
        .style(theme::sidebar_header_style)
        .width(Length::Fill);

        column![
            insp_header,
            container(scrollable(panel))
                .padding([4, 8])
                .width(Length::Fill)
                .height(Length::Fill)
                .style(theme::sidebar_style),
        ]
        .spacing(0)
        .width(Length::FillPortion(3))
        .height(Length::Fill)
        .into()
    }

    fn terminal_view(&self) -> Element<'_, Message> {
        let term_header = container(
            row![
                text("TERMINAL").size(11),
                button("Restart").on_press(Message::RestartTerminal).style(theme::toolbar_button_style).padding([2, 8]),
                button("Clear").on_press(Message::ClearTerminal).style(theme::toolbar_button_style).padding([2, 8]),
            ]
            .spacing(6)
        )
        .padding([4, 10])
        .style(theme::panel_header_style)
        .width(Length::Fill);

        let mut output = Column::new().spacing(1);
        for line in &self.terminal.lines {
            output = output.push(text(line.clone()).size(13));
        }

        let input_row = row![
            text("❯ ").size(13),
            text_input("", &self.terminal.input)
                .on_input(Message::TerminalInputChanged)
                .padding([5, 8])
                .style(theme::text_input_style)
                .width(Length::Fill),
            button("Run").on_press(Message::RunTerminalCommand).style(theme::accent_button_style).padding([5, 12]),
        ]
        .spacing(6)
        .padding([4, 8]);

        container(
            column![
                term_header,
                scrollable(output).height(Length::Fixed(150.0)),
                input_row,
            ]
            .spacing(0)
        )
        .height(Length::Fixed(220.0))
        .width(Length::Fill)
        .style(theme::terminal_style)
        .into()
    }

    fn palette_view(&self) -> Element<'_, Message> {
        let mut panel = Column::new().spacing(4);

        panel = panel.push(
            text_input("⌘  Type a command…", &self.palette_query)
                .on_input(Message::PaletteQueryChanged)
                .padding(10)
                .style(theme::text_input_style)
                .width(Length::Fill),
        );

        for command in self.palette_matches().into_iter().take(10) {
            let label = command.label.clone();
            let detail = command.detail;
            panel = panel.push(
                button(
                    row![
                        text(label).size(14),
                        text(format!(" — {detail}")).size(12),
                    ]
                    .spacing(0)
                )
                .on_press(Message::ExecutePaletteCommand(command.id))
                .style(theme::palette_item_style)
                .padding([6u16, 12u16])
                .width(Length::Fill),
            );
        }

        panel = panel.push(
            row![
                button("↵ Run first").on_press(Message::RunFirstPaletteCommand).style(theme::accent_button_style),
                button("✕ Close").on_press(Message::ClosePalette).style(theme::toolbar_button_style),
            ]
            .spacing(8)
            .padding([6, 0]),
        );

        container(container(panel).padding(10).style(theme::palette_style))
            .width(Length::Fill)
            .padding([0, 200])
            .into()
    }

    fn reload_workspace(&mut self) {
        self.explorer.refresh(&self.workspace_root);
    }

    fn refresh_git(&mut self) {
        let focused_path = self
            .focused_tab()
            .map(|tab| tab.resolved_path(&self.workspace_root));
        let keep_branch = self.git_ui.branch_input.clone();
        self.git_panel = self.git_service.inspect(&self.workspace_root, focused_path.as_deref());

        if keep_branch.trim().is_empty() {
            self.git_ui.branch_input = self.git_panel.branch_name.clone();
        }

        if let Some(path) = focused_path.as_deref() {
            self.git_ui.file_log = self.git_service.file_history(&self.workspace_root, path, 8);
            self.git_ui.blame_preview = self.git_service.blame_file(&self.workspace_root, path, 10);
        } else {
            self.git_ui.file_log = vec!["Open a tracked file to preview Git history.".to_string()];
            self.git_ui.blame_preview = vec!["Open a tracked file to preview git blame.".to_string()];
        }
    }

    fn stage_all_git(&mut self) {
        match self.git_service.stage_all(&self.workspace_root) {
            Ok(note) => {
                self.reload_workspace();
                self.refresh_git();
                self.status = note;
            }
            Err(error) => self.status = error,
        }
    }

    fn unstage_all_git(&mut self) {
        match self.git_service.unstage_all(&self.workspace_root) {
            Ok(note) => {
                self.refresh_git();
                self.status = note;
            }
            Err(error) => self.status = error,
        }
    }

    fn commit_git(&mut self) {
        match self.git_service.commit_all(&self.workspace_root, &self.git_ui.commit_message) {
            Ok(note) => {
                self.git_ui.commit_message.clear();
                self.reload_workspace();
                self.refresh_git();
                self.status = note;
            }
            Err(error) => self.status = error,
        }
    }

    fn checkout_git_branch(&mut self) {
        match self.git_service.checkout_branch(&self.workspace_root, &self.git_ui.branch_input) {
            Ok(note) => {
                self.reload_workspace();
                self.refresh_git();
                self.status = note;
            }
            Err(error) => self.status = error,
        }
    }

    fn create_git_branch(&mut self) {
        match self.git_service.create_and_checkout_branch(&self.workspace_root, &self.git_ui.branch_input) {
            Ok(note) => {
                self.reload_workspace();
                self.refresh_git();
                self.status = note;
            }
            Err(error) => self.status = error,
        }
    }

    fn stage_focused_git(&mut self) {
        let Some(path) = self
            .focused_tab()
            .map(|tab| tab.resolved_path(&self.workspace_root))
        else {
            self.status = "Open a file before staging it.".into();
            return;
        };

        match self.git_service.stage_path(&self.workspace_root, &path) {
            Ok(note) => {
                self.refresh_git();
                self.status = note;
            }
            Err(error) => self.status = error,
        }
    }

    fn unstage_focused_git(&mut self) {
        let Some(path) = self
            .focused_tab()
            .map(|tab| tab.resolved_path(&self.workspace_root))
        else {
            self.status = "Open a file before unstaging it.".into();
            return;
        };

        match self.git_service.unstage_path(&self.workspace_root, &path) {
            Ok(note) => {
                self.refresh_git();
                self.status = note;
            }
            Err(error) => self.status = error,
        }
    }

    fn discard_focused_git(&mut self) {
        let Some(path) = self
            .focused_tab()
            .map(|tab| tab.resolved_path(&self.workspace_root))
        else {
            self.status = "Open a file before discarding changes.".into();
            return;
        };

        match self.git_service.discard_path_changes(&self.workspace_root, &path) {
            Ok(note) => {
                if path.exists() {
                    if let Ok(source) = fs::read_to_string(&path) {
                        if let Some(index) = self.editors.focused_tab_index() {
                            if let Some(tab) = self.editors.tabs.get_mut(index) {
                                tab.content = text_editor::Content::with_text(&source);
                                tab.dirty = false;
                                tab.refresh_analysis();
                            }
                        }
                    }
                }
                self.reload_workspace();
                self.refresh_git();
                self.status = note;
                self.refresh_live_diagnostics();
            }
            Err(error) => self.status = error,
        }
    }

    fn preview_merge_git(&mut self) {
        match self.git_service.merge_preview(&self.workspace_root, &self.git_ui.branch_input, 12) {
            Ok(lines) => {
                self.git_ui.merge_preview = lines;
                self.status = "Git merge preview refreshed.".into();
            }
            Err(error) => {
                self.git_ui.merge_preview = vec![error.clone()];
                self.status = error;
            }
        }
    }

    fn preview_rebase_git(&mut self) {
        match self.git_service.rebase_preview(&self.workspace_root, &self.git_ui.branch_input, 12) {
            Ok(lines) => {
                self.git_ui.rebase_preview = lines;
                self.status = "Git rebase preview refreshed.".into();
            }
            Err(error) => {
                self.git_ui.rebase_preview = vec![error.clone()];
                self.status = error;
            }
        }
    }

    fn stash_save_git(&mut self) {
        match self.git_service.stash_save(&self.workspace_root, &self.git_ui.stash_message, true) {
            Ok(note) => {
                self.git_ui.stash_message.clear();
                self.reload_workspace();
                self.refresh_git();
                self.status = note;
            }
            Err(error) => self.status = error,
        }
    }

    fn stash_pop_git(&mut self) {
        let Some(index) = self.git_ui.selected_stash else {
            self.status = "Select a stash first.".into();
            return;
        };
        match self.git_service.stash_pop(&self.workspace_root, index) {
            Ok(note) => {
                self.git_ui.selected_stash = None;
                self.reload_workspace();
                self.refresh_git();
                self.status = note;
                self.refresh_live_diagnostics();
            }
            Err(error) => self.status = error,
        }
    }

    fn stash_apply_git(&mut self) {
        let Some(index) = self.git_ui.selected_stash else {
            self.status = "Select a stash first.".into();
            return;
        };
        match self.git_service.stash_apply(&self.workspace_root, index) {
            Ok(note) => {
                self.reload_workspace();
                self.refresh_git();
                self.status = note;
                self.refresh_live_diagnostics();
            }
            Err(error) => self.status = error,
        }
    }

    fn stash_drop_git(&mut self) {
        let Some(index) = self.git_ui.selected_stash else {
            self.status = "Select a stash first.".into();
            return;
        };
        match self.git_service.stash_drop(&self.workspace_root, index) {
            Ok(note) => {
                self.git_ui.selected_stash = None;
                self.refresh_git();
                self.status = note;
            }
            Err(error) => self.status = error,
        }
    }

    fn cherry_pick_git(&mut self) {
        match self.git_service.cherry_pick(&self.workspace_root, &self.git_ui.cherry_pick) {
            Ok(note) => {
                self.git_ui.cherry_pick.clear();
                self.reload_workspace();
                self.refresh_git();
                self.status = note;
                self.refresh_live_diagnostics();
            }
            Err(error) => self.status = error,
        }
    }

    fn new_tab(&mut self) {
        let tab = DocumentTab::new_scratch(self.editors.next_scratch);
        self.editors.next_scratch += 1;

        self.editors.tabs.push(tab);
        let index = self.editors.tabs.len() - 1;
        self.assign_to_pane(self.editors.focused_pane, index);
        self.status = "Created a new tab.".to_string();
        self.refresh_live_diagnostics();
        self.refresh_git();
    }

    fn open_file(&mut self, path: PathBuf) {
        if let Some(existing) = self
            .editors.tabs
            .iter()
            .position(|tab| tab.path.as_deref() == Some(path.as_path()))
        {
            self.assign_to_pane(self.editors.focused_pane, existing);
            self.status = format!("Focused {}", path.display());
            self.refresh_live_diagnostics();
            self.refresh_git();
            return;
        }

        match fs::read_to_string(&path) {
            Ok(source) => {
                let tab = DocumentTab::from_file(path.clone(), source);
                self.editors.tabs.push(tab);
                let index = self.editors.tabs.len() - 1;
                self.assign_to_pane(self.editors.focused_pane, index);
                self.status = format!("Opened {}", path.display());
                self.refresh_live_diagnostics();
                self.refresh_git();
            }
            Err(error) => {
                self.status = format!("Failed to open {}: {}", path.display(), error);
            }
        }
    }

    fn save_focused(&mut self) {
        let Some(index) = self.editors.tab_index_for_pane(self.editors.focused_pane) else {
            self.status = "No active tab to save.".into();
            return;
        };

        let (target_path, content_text) = {
            let tab = &self.editors.tabs[index];
            let path = tab.resolved_path(&self.workspace_root);
            (path, tab.text())
        };

        match fs::write(&target_path, content_text) {
            Ok(_) => {
                if let Some(tab) = self.editors.tabs.get_mut(index) {
                    tab.path = Some(target_path.clone());
                    tab.title = target_path
                        .file_name()
                        .and_then(|name| name.to_str())
                        .unwrap_or(&tab.title)
                        .to_string();
                    tab.dirty = false;
                    tab.refresh_analysis();
                }

                self.reload_workspace();
                self.refresh_git();
                self.status = format!("Saved {}", target_path.display());
                self.refresh_live_diagnostics();
            }
            Err(error) => {
                self.status = format!("Failed to save {}: {}", target_path.display(), error);
            }
        }
    }

    fn close_tab(&mut self, index: usize) {
        if index >= self.editors.tabs.len() {
            return;
        }

        self.editors.tabs.remove(index);

        self.editors.primary_tab = remap_index(self.editors.primary_tab, index, self.editors.tabs.len());
        self.editors.secondary_tab = remap_index(self.editors.secondary_tab, index, self.editors.tabs.len());

        if self.editors.tabs.is_empty() {
            self.editors.primary_tab = None;
            self.editors.secondary_tab = None;
        }

        self.refresh_git();
        self.status = "Closed tab.".to_string();
        self.refresh_live_diagnostics();
    }

    fn assign_focused_tab(&mut self, index: usize) {
        self.assign_to_pane(self.editors.focused_pane, index);
    }

    fn assign_to_pane(&mut self, pane: EditorPane, index: usize) {
        match pane {
            EditorPane::Primary => self.editors.primary_tab = Some(index),
            EditorPane::Secondary => {
                if self.editors.split_open {
                    self.editors.secondary_tab = Some(index);
                } else {
                    self.editors.primary_tab = Some(index);
                }
            }
        }
    }


    fn focused_tab(&self) -> Option<&DocumentTab> {
        self.editors.tab_index_for_pane(self.editors.focused_pane)
            .and_then(|index| self.editors.tabs.get(index))
    }

    fn focused_tab_snapshot(&self) -> Option<(PathBuf, String, usize, usize)> {
        let tab = self.focused_tab()?;
        let path = tab.resolved_path(&self.workspace_root);
        let text = tab.text();
        let (line, col) = tab.cursor_line_column();
        Some((path, text, line, col))
    }

    fn palette_matches(&self) -> Vec<palette::PaletteCommand> {
        palette::filter(
            palette::commands(
                self.editors.split_open,
                self.terminal_open,
                self.explorer.visible,
                self.inspector_visible,
                self.lsp_client.is_some(),
                self.git_panel.repo_found,
            ),
            &self.palette_query,
        )
    }

    fn execute_command(&mut self, id: CommandId) {
        match id {
            CommandId::NewFile => self.new_tab(),
            CommandId::SaveFile => self.save_focused(),
            CommandId::ReloadWorkspace => {
                self.reload_workspace();
                self.refresh_git();
                self.status = "Workspace reloaded.".into();
            }
            CommandId::ToggleExplorer => {
                self.explorer.visible = !self.explorer.visible;
            }
            CommandId::ToggleInspector => {
                self.inspector_visible = !self.inspector_visible;
            }
            CommandId::ToggleTerminal => {
                self.terminal_open = !self.terminal_open;
            }
            CommandId::ToggleSplit => {
                self.editors.split_open = !self.editors.split_open;
            }
            CommandId::FocusPrimary => self.editors.focused_pane = EditorPane::Primary,
            CommandId::FocusSecondary => {
                if self.editors.split_open {
                    self.editors.focused_pane = EditorPane::Secondary;
                }
            }
            CommandId::GrowPrimary => {
                self.editors.primary_weight = (self.editors.primary_weight + 1).min(9);
                self.editors.secondary_weight = self.editors.secondary_weight.saturating_sub(1).max(1);
            }
            CommandId::GrowSecondary => {
                self.editors.secondary_weight = (self.editors.secondary_weight + 1).min(9);
                self.editors.primary_weight = self.editors.primary_weight.saturating_sub(1).max(1);
            }
            CommandId::RefreshRustTooling => {
                self.cargo_fallback = workspace::cargo_check_lines(&self.workspace_root, 12);
            }
            CommandId::ClearTerminal => self.terminal.clear(),
            CommandId::RestartTerminal => self.terminal.restart(&self.workspace_root),
            CommandId::ConnectLsp => self.connect_lsp(),
            CommandId::DisconnectLsp => self.disconnect_lsp(),
            CommandId::HoverAtCursor => self.hover_at_cursor(),
            CommandId::DefinitionAtCursor => self.definition_at_cursor(),
            CommandId::RefreshLspDiagnostics => self.refresh_live_diagnostics(),
            CommandId::RefreshGit => self.refresh_git(),
            CommandId::StageAllGit => self.stage_all_git(),
            CommandId::UnstageAllGit => self.unstage_all_git(),
            CommandId::CommitGit => self.commit_git(),
            CommandId::CheckoutGitBranch => self.checkout_git_branch(),
            CommandId::CreateGitBranch => self.create_git_branch(),
            CommandId::StageFocusedGit => self.stage_focused_git(),
            CommandId::UnstageFocusedGit => self.unstage_focused_git(),
            CommandId::DiscardFocusedGit => self.discard_focused_git(),
            CommandId::PreviewMergeGit => self.preview_merge_git(),
            CommandId::PreviewRebaseGit => self.preview_rebase_git(),
        }
    }

    fn connect_lsp(&mut self) {
        self.disconnect_lsp();

        match RustAnalyzerClient::start(&self.workspace_root) {
            Ok((client, panel)) => {
                self.lsp_client = Some(client);
                self.lsp_panel = panel;
                self.status = "rust-analyzer connected.".into();
                self.refresh_live_diagnostics();
            }
            Err(error) => {
                self.lsp_client = None;
                self.lsp_panel = LspPanelState {
                    connected: false,
                    server_label: "rust-analyzer".to_string(),
                    notes: vec![error.clone()],
                    hover_preview: None,
                    definition_preview: None,
                    diagnostics: Vec::new(),
                };
                self.status = error;
            }
        }
    }

    fn disconnect_lsp(&mut self) {
        if let Some(client) = self.lsp_client.as_mut() {
            client.stop();
        }

        self.lsp_client = None;
        self.lsp_panel.connected = false;
        self.lsp_panel
            .notes
            .push("LSP session stopped.".to_string());
        self.status = "rust-analyzer disconnected.".into();
    }

    fn hover_at_cursor(&mut self) {
        let Some((path, text, line, col)) = self.focused_tab_snapshot() else {
            self.status = "Open a file before requesting hover.".into();
            return;
        };

        if !lsp_client::file_ready(&path) {
            self.status = "Hover is wired for Rust files in this prototype.".into();
            return;
        }

        let Some(client) = self.lsp_client.as_mut() else {
            self.status = "Connect rust-analyzer first.".into();
            return;
        };

        match client.hover(&path, &text, line, col) {
            Ok(result) => {
                self.lsp_panel.hover_preview = Some(result);
                self.lsp_panel.connected = true;
                self.lsp_panel.server_label = client.server_label.clone();
                self.status = "Hover response received.".into();
            }
            Err(error) => {
                self.lsp_panel
                    .notes
                    .push(format!("Hover request failed: {error}"));
                self.status = "Hover request failed.".into();
            }
        }
    }

    fn definition_at_cursor(&mut self) {
        let Some((path, text, line, col)) = self.focused_tab_snapshot() else {
            self.status = "Open a file before requesting goto-definition.".into();
            return;
        };

        if !lsp_client::file_ready(&path) {
            self.status = "Definition is wired for Rust files in this prototype.".into();
            return;
        }

        let Some(client) = self.lsp_client.as_mut() else {
            self.status = "Connect rust-analyzer first.".into();
            return;
        };

        match client.definition(&path, &text, line, col) {
            Ok(result) => {
                self.lsp_panel.definition_preview = Some(result);
                self.lsp_panel.connected = true;
                self.lsp_panel.server_label = client.server_label.clone();
                self.status = "Definition response received.".into();
            }
            Err(error) => {
                self.lsp_panel
                    .notes
                    .push(format!("Definition request failed: {error}"));
                self.status = "Definition request failed.".into();
            }
        }
    }

    fn refresh_live_diagnostics(&mut self) {
        self.cargo_fallback = workspace::cargo_check_lines(&self.workspace_root, 12);

        let Some((path, text, _, _)) = self.focused_tab_snapshot() else {
            return;
        };

        if !lsp_client::file_ready(&path) {
            self.lsp_panel.diagnostics = self.cargo_fallback.clone();
            return;
        }

        if let Some(client) = self.lsp_client.as_mut() {
            match client.diagnostics(&path, &text) {
                Ok(items) => {
                    self.lsp_panel.connected = true;
                    self.lsp_panel.server_label = client.server_label.clone();
                    self.lsp_panel.diagnostics = items;
                    lsp_client::enrich_with_fallback(&mut self.lsp_panel, &self.cargo_fallback);
                    self.status = "Live diagnostics refreshed.".into();
                }
                Err(error) => {
                    self.lsp_panel
                        .notes
                        .push(format!("Diagnostic request failed: {error}"));
                    self.lsp_panel.diagnostics = self.cargo_fallback.clone();
                    self.status = "Fell back to cargo diagnostics.".into();
                }
            }
        } else {
            self.lsp_panel.diagnostics = self.cargo_fallback.clone();
        }
    }


}

fn remap_index(current: Option<usize>, removed: usize, len_after: usize) -> Option<usize> {
    match current {
        None => None,
        Some(_) if len_after == 0 => None,
        Some(index) if index == removed => {
            if removed >= len_after {
                Some(len_after - 1)
            } else {
                Some(removed)
            }
        }
        Some(index) if index > removed => Some(index - 1),
        Some(index) => Some(index),
    }
}
