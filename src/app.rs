use std::fs;
use std::path::PathBuf;

use iced::widget::{
    button, column, container, mouse_area, row, scrollable, text, text_editor, text_input, Column,
};
use iced::{Alignment, Element, Length, Subscription};
use rfd::FileDialog;

use crate::components::activity_bar;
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
use crate::components::icons::{icon, IconName};
use crate::components::menu_bar;
use crate::components::search_panel;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActivityPanel {
    Explorer,
    Search,
    SourceControl,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TopMenu {
    File,
    Edit,
    Selection,
    View,
    Terminal,
    Help,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    NewFile,
    Save,
    OpenFolder,
    OpenWorkspaceFile,
    ReloadWorkspace,
    ToggleEditorFind,
    FindNext,
    FindPrevious,
    TogglePalette,
    ToggleSplit,
    FocusPrimary,
    FocusSecondary,
    WidenPrimary,
    WidenSecondary,
    ShowExplorer,
    ShowSearch,
    ShowSourceControl,
    ToggleTerminal,
    RunTerminalCommand,
    ClearTerminal,
    RestartTerminal,
    ConnectLsp,
    DisconnectLsp,
    RefreshDiagnostics,
}

#[derive(Debug, Clone)]
pub enum Message {
    ExplorerFilterChanged(String),
    OpenFile(PathBuf),
    ActivateTab(usize),
    CloseTab(usize),
    FocusPane(EditorPane),
    ToggleSplit,
    WidenPrimary,
    WidenSecondary,
    ToggleTerminal,
    FindQueryChanged(String),
    FindNext,
    FindPrevious,
    ToggleEditorFind,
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
    OpenMenu(TopMenu),
    CloseMenu,
    ToggleRecentMenu,
    RunMenuAction(MenuAction),
    SelectActivityPanel(ActivityPanel),
    SidebarSearchQueryChanged(String),
    OpenRecentWorkspace(usize),
}

pub use crate::components::editor_manager::SearchDirection;



pub struct ForgeCode {
    workspace_root: PathBuf,
    workspace: workspace::WorkspaceState,
    recent_workspaces: Vec<workspace::RecentWorkspace>,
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
    terminal_open: bool,
    palette_open: bool,
    palette_query: String,
    active_panel: ActivityPanel,
    open_menu: Option<TopMenu>,
    recent_menu_open: bool,
    sidebar_search_query: String,
    editor_find_visible: bool,
}

impl Default for ForgeCode {
    fn default() -> Self {
        let workspace = crate::workspace::default_state();
        let workspace_root = workspace.primary_root.clone();
        let git_service: Box<dyn crate::git_panel::GitService> = Box::new(crate::git_panel::RealGitService);
        let git_panel = git_service.inspect(&workspace_root, None);

        Self {
            workspace_root: workspace_root.clone(),
            workspace: workspace.clone(),
            recent_workspaces: workspace::load_recent_workspaces(),
            explorer: Explorer::new(&workspace),
            editors: EditorManager::new(),
            terminal: TerminalState::default(),
            lsp_panel: LspPanelState::default(),
            lsp_client: None,
            cargo_fallback: workspace::cargo_check_lines(&workspace_root, 12),
            git_service,
            git_panel,
            git_ui: GitUI::new(),
            status: format!("Loaded workspace: {}", workspace.display_name),
            terminal_open: true,
            palette_open: false,
            palette_query: String::new(),
            active_panel: ActivityPanel::Explorer,
            open_menu: None,
            recent_menu_open: false,
            sidebar_search_query: String::new(),
            editor_find_visible: false,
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
        if !matches!(message, Message::OpenMenu(_)) {
            if !matches!(message, Message::ToggleRecentMenu) {
                self.open_menu = None;
                self.recent_menu_open = false;
            }
        }

        match message {
            Message::ExplorerFilterChanged(value) => self.explorer.filter = value,
            Message::SidebarSearchQueryChanged(value) => self.sidebar_search_query = value,
            Message::OpenFile(path) => self.open_file(path),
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
            Message::ToggleEditorFind => {
                self.editor_find_visible = !self.editor_find_visible;
                self.status = if self.editor_find_visible {
                    "Find in file opened.".into()
                } else {
                    "Find in file closed.".into()
                };
            }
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
            Message::OpenMenu(menu) => {
                self.recent_menu_open = false;
                self.open_menu = if self.open_menu == Some(menu) {
                    None
                } else {
                    Some(menu)
                };
            }
            Message::CloseMenu => {
                self.open_menu = None;
                self.recent_menu_open = false;
            }
            Message::ToggleRecentMenu => {
                if self.open_menu == Some(TopMenu::File) {
                    self.recent_menu_open = !self.recent_menu_open;
                }
            }
            Message::RunMenuAction(action) => self.run_menu_action(action),
            Message::SelectActivityPanel(panel) => {
                self.active_panel = panel;
                self.status = match panel {
                    ActivityPanel::Explorer => "Explorer focused.".into(),
                    ActivityPanel::Search => "Search focused.".into(),
                    ActivityPanel::SourceControl => "Source Control focused.".into(),
                };
            }
            Message::OpenRecentWorkspace(index) => self.open_recent_workspace(index),
        }
    }

    fn view(&self) -> Element<'_, Message> {
        let top_bar = menu_bar::view(self.open_menu, self.recent_menu_open, &self.recent_workspaces);
        let utility_bar = self.utility_strip();

        let sidebar = match self.active_panel {
            ActivityPanel::Explorer => self.explorer.view(),
            ActivityPanel::Search => {
                let results = workspace::search_files(&self.explorer.roots, &self.sidebar_search_query, 200);
                search_panel::view(&self.sidebar_search_query, results)
            }
            ActivityPanel::SourceControl => self.source_control_view(),
        };

        let content_row = row![
            activity_bar::view(self.active_panel),
            sidebar,
            self.editors.view(self.editor_find_visible)
        ]
        .spacing(0)
        .height(Length::Fill);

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
        let lsp_label = if self.lsp_panel.connected { "LSP" } else { "LSP offline" };
        let branch_label = if self.git_panel.repo_found {
            format!(" {}", self.git_panel.branch_name)
        } else {
            "no git".to_string()
        };
        let workspace_label = if self.workspace.folders.len() > 1 {
            format!("{} ({} roots)", self.workspace.display_name, self.workspace.folders.len())
        } else {
            self.workspace.display_name.clone()
        };
        let status_bar = container(
            row![
                text(workspace_label).size(13),
                text("  │  ").size(13),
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

        let rest = column![
            utility_bar,
            palette_panel,
            content_row,
            terminal_panel,
            status_bar
        ];
        let rest: Element<'_, Message> = if self.open_menu.is_some() {
            mouse_area(rest).on_press(Message::CloseMenu).into()
        } else {
            rest.into()
        };

        container(
            column![
                top_bar,
                rest
            ]
        )
        .width(Length::Fill)
        .height(Length::Fill)
        .style(theme::app_background_style)
        .into()
    }

    fn utility_strip(&self) -> Element<'_, Message> {
        let source_label = match self.workspace.kind {
            workspace::WorkspaceKind::Folder => "folder".to_string(),
            workspace::WorkspaceKind::WorkspaceFile => self
                .workspace
                .source_path
                .as_ref()
                .and_then(|path| path.file_name().and_then(|name| name.to_str()))
                .map(|name| format!("workspace: {name}"))
                .unwrap_or_else(|| "workspace file".to_string()),
        };
        let primary_path = compact_path(&self.workspace_root, 56);
        let primary_line = if self.workspace.folders.len() > 1 {
            format!("{} · {} folders", self.workspace.display_name, self.workspace.folders.len())
        } else {
            self.workspace.display_name.clone()
        };
        let secondary_line = format!("{source_label} · {primary_path}");

        container(
            row![
                icon(IconName::FolderOpen, 16.0, theme::palette().text_muted),
                container(
                    column![
                        text(primary_line).size(13),
                        text(secondary_line).size(11),
                    ]
                    .spacing(2)
                )
                    .width(Length::Fill),
                button(
                    row![
                        icon(IconName::FolderOpen, 14.0, theme::palette().text_white),
                        text("Open").size(12),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center)
                )
                .on_press(Message::RunMenuAction(MenuAction::OpenFolder))
                .style(theme::toolbar_button_style)
                .padding([6, 10]),
                button(
                    row![
                        icon(IconName::Palette, 14.0, theme::palette().text_white),
                        text("Palette").size(12),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center)
                )
                .on_press(Message::TogglePalette)
                .style(theme::toolbar_button_style)
                .padding([6, 10]),
                button(
                    row![
                        icon(IconName::Terminal, 14.0, theme::palette().text_white),
                        text(if self.terminal_open { "Hide Terminal" } else { "Show Terminal" }).size(12),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center)
                )
                .on_press(Message::ToggleTerminal)
                .style(theme::toolbar_button_style)
                .padding([6, 10]),
            ]
            .spacing(10)
            .align_y(Alignment::Center)
        )
        .padding([8, 12])
        .width(Length::Fill)
        .style(theme::utility_strip_style)
        .into()
    }

    fn source_control_view(&self) -> Element<'_, Message> {
        let header = container(text("SOURCE CONTROL").size(13))
            .padding([6, 12])
            .style(theme::sidebar_header_style)
            .width(Length::Fill);
        let primary_name = self.workspace.folders.first().map(|folder| folder.name.as_str());

        column![
            header,
            container(scrollable(self.git_ui.view_sidebar_section(
                &self.git_panel,
                primary_name,
                self.workspace.folders.len() > 1,
            )))
            .padding([8, 10])
            .width(Length::Fixed(320.0))
            .height(Length::Fill)
            .style(theme::sidebar_style)
        ]
        .spacing(0)
        .width(Length::Fixed(320.0))
        .height(Length::Fill)
        .into()
    }

    fn terminal_view(&self) -> Element<'_, Message> {
        let term_header = container(
            row![
                text("TERMINAL · PTY").size(13),
                button("Restart").on_press(Message::RestartTerminal).style(theme::toolbar_button_style).padding([4, 10]),
                button("Clear").on_press(Message::ClearTerminal).style(theme::toolbar_button_style).padding([4, 10]),
            ]
            .spacing(8)
        )
        .padding([6, 12])
        .style(theme::panel_header_style)
        .width(Length::Fill);

        let mut output = Column::new().spacing(4).padding([8, 10]);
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
            button("Run").on_press(Message::RunTerminalCommand).style(theme::accent_button_style).padding([6, 14]),
        ]
        .spacing(8)
        .padding([8, 10]);

        container(
            column![
                term_header,
                scrollable(output).height(Length::Fixed(156.0)),
                input_row,
            ]
            .spacing(0)
        )
        .height(Length::Fixed(240.0))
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

    fn run_menu_action(&mut self, action: MenuAction) {
        match action {
            MenuAction::NewFile => self.new_tab(),
            MenuAction::Save => self.save_focused(),
            MenuAction::OpenFolder => self.open_folder_dialog(),
            MenuAction::OpenWorkspaceFile => self.open_workspace_file_dialog(),
            MenuAction::ReloadWorkspace => {
                self.reload_workspace();
                self.refresh_git();
                self.status = "Workspace reloaded.".into();
            }
            MenuAction::ToggleEditorFind => {
                self.editor_find_visible = true;
                self.status = "Find in file opened.".into();
            }
            MenuAction::FindNext => self.status = self.editors.move_search(SearchDirection::Forward),
            MenuAction::FindPrevious => self.status = self.editors.move_search(SearchDirection::Backward),
            MenuAction::TogglePalette => {
                self.palette_open = true;
                self.palette_query.clear();
            }
            MenuAction::ToggleSplit => self.update(Message::ToggleSplit),
            MenuAction::FocusPrimary => self.editors.focused_pane = EditorPane::Primary,
            MenuAction::FocusSecondary => {
                if self.editors.split_open {
                    self.editors.focused_pane = EditorPane::Secondary;
                }
            }
            MenuAction::WidenPrimary => self.update(Message::WidenPrimary),
            MenuAction::WidenSecondary => self.update(Message::WidenSecondary),
            MenuAction::ShowExplorer => self.active_panel = ActivityPanel::Explorer,
            MenuAction::ShowSearch => self.active_panel = ActivityPanel::Search,
            MenuAction::ShowSourceControl => self.active_panel = ActivityPanel::SourceControl,
            MenuAction::ToggleTerminal => self.update(Message::ToggleTerminal),
            MenuAction::RunTerminalCommand => self.update(Message::RunTerminalCommand),
            MenuAction::ClearTerminal => self.terminal.clear(),
            MenuAction::RestartTerminal => self.terminal.restart(&self.workspace_root),
            MenuAction::ConnectLsp => self.connect_lsp(),
            MenuAction::DisconnectLsp => self.disconnect_lsp(),
            MenuAction::RefreshDiagnostics => self.refresh_live_diagnostics(),
        }
    }

    fn open_folder_dialog(&mut self) {
        let Some(path) = FileDialog::new().pick_folder() else {
            self.status = "Open folder canceled.".into();
            return;
        };

        self.apply_workspace(
            workspace::folder_state(path.clone()),
            workspace::WorkspaceKind::Folder,
            path,
            Vec::new(),
        );
    }

    fn open_workspace_file_dialog(&mut self) {
        let Some(path) = FileDialog::new()
            .add_filter("VS Code Workspace", &["code-workspace", "json"])
            .pick_file()
        else {
            self.status = "Open workspace canceled.".into();
            return;
        };

        match workspace::load_workspace_file(&path) {
            Ok((state, warnings)) => {
                self.apply_workspace(state, workspace::WorkspaceKind::WorkspaceFile, path, warnings);
            }
            Err(error) => self.status = error,
        }
    }

    fn open_recent_workspace(&mut self, index: usize) {
        let Some(item) = self.recent_workspaces.get(index).cloned() else {
            self.status = "Recent workspace was not found.".into();
            return;
        };

        if !item.path.exists() {
            self.recent_workspaces.retain(|entry| entry.path != item.path);
            workspace::save_recent_workspaces(&self.recent_workspaces);
            self.status = "Recent workspace path no longer exists.".into();
            return;
        }

        match item.kind {
            workspace::WorkspaceKind::Folder => self.apply_workspace(
                workspace::folder_state(item.path.clone()),
                workspace::WorkspaceKind::Folder,
                item.path,
                Vec::new(),
            ),
            workspace::WorkspaceKind::WorkspaceFile => match workspace::load_workspace_file(&item.path) {
                Ok((state, warnings)) => {
                    self.apply_workspace(state, workspace::WorkspaceKind::WorkspaceFile, item.path, warnings);
                }
                Err(error) => self.status = error,
            },
        }
    }

    fn apply_workspace(
        &mut self,
        workspace_state: workspace::WorkspaceState,
        recent_kind: workspace::WorkspaceKind,
        recent_path: PathBuf,
        warnings: Vec<String>,
    ) {
        self.workspace_root = workspace_state.primary_root.clone();
        self.workspace = workspace_state;
        self.reload_workspace();
        self.sidebar_search_query.clear();
        self.cargo_fallback = workspace::cargo_check_lines(&self.workspace_root, 12);
        self.refresh_git();
        self.terminal.restart(&self.workspace_root);
        workspace::register_recent_workspace(
            &mut self.recent_workspaces,
            recent_kind,
            self.workspace.display_name.clone(),
            recent_path,
        );
        workspace::save_recent_workspaces(&self.recent_workspaces);
        self.status = if warnings.is_empty() {
            format!("Loaded workspace: {}", self.workspace.display_name)
        } else {
            format!("Loaded workspace: {} ({})", self.workspace.display_name, warnings.join("; "))
        };
    }

    fn reload_workspace(&mut self) {
        self.explorer.refresh(&self.workspace);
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
                self.active_panel == ActivityPanel::Explorer,
                false,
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
                self.active_panel = ActivityPanel::Explorer;
            }
            CommandId::ToggleInspector => {
                self.status = "Inspector was replaced by the left sidebar.".into();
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

fn compact_path(path: &std::path::Path, max_chars: usize) -> String {
    let text = path.display().to_string();
    let total = text.chars().count();
    if total <= max_chars {
        return text;
    }

    let keep = max_chars.saturating_sub(3);
    let tail: String = text
        .chars()
        .rev()
        .take(keep)
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    format!("...{tail}")
}
