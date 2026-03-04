use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use iced::widget::{
    button, container, mouse_area, row, scrollable, text, text_editor, text_input, Column,
};
use iced::{Alignment, Element, Length, Subscription, Task};
use rfd::FileDialog;

use crate::components::activity_bar;
use crate::components::editor_manager::EditorManager;
use crate::components::explorer::Explorer;
use crate::components::git_ui::GitUI;
use crate::components::icons::{icon, IconName};
use crate::components::menu_bar;
use crate::components::search_panel;
use crate::editor::DocumentTab;
use crate::editor::EditorPane;
use crate::git_panel::{self, GitPanelState};
use crate::lsp_client::{self, LanguageServerClient, LspPanelState};
use crate::palette::{self, CommandId};
use crate::terminal_pty::TerminalState;
use crate::theme;
use crate::workspace;

mod command_ops;
mod editor_ops;
mod git_ops;
mod lsp_ops;
mod ui;
mod workspace_ops;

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
    DebounceTick,
    CargoCheckReady(Vec<String>),
    GitStatusReady(GitPanelState),
    #[allow(dead_code)]
    LspDiagnosticsReady(Vec<String>),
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
    lsp_clients: HashMap<String, LanguageServerClient>,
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
    analysis_pending: bool,
    bg_cargo_running: bool,
    bg_git_running: bool,
    bg_lsp_running: bool,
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
            lsp_clients: HashMap::new(),
            cargo_fallback: Vec::new(),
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
            analysis_pending: false,
            bg_cargo_running: false,
            bg_git_running: false,
            bg_lsp_running: false,
        }
    }
}

pub fn update(state: &mut ForgeCode, message: Message) -> Task<Message> {
    state.update(message)
}

pub fn view(state: &ForgeCode) -> Element<'_, Message> {
    state.view()
}

pub fn subscription(_state: &ForgeCode) -> Subscription<Message> {
    Subscription::run(|| {
        iced::stream::channel(1, |mut output: iced::futures::channel::mpsc::Sender<Message>| async move {
            use iced::futures::SinkExt;
            loop {
                let (tx, rx) = iced::futures::channel::oneshot::channel::<()>();
                std::thread::spawn(move || {
                    std::thread::sleep(Duration::from_millis(300));
                    let _ = tx.send(());
                });
                let _ = rx.await;
                let _ = output.send(Message::DebounceTick).await;
            }
        })
    })
}

impl ForgeCode {
    fn update(&mut self, message: Message) -> Task<Message> {
        if !matches!(message, Message::OpenMenu(_) | Message::DebounceTick) {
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
                self.refresh_live_diagnostics();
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
                self.refresh_live_diagnostics();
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
                        tab.last_edit = Some(Instant::now());
                        tab.clear_diagnostic_spans();
                        self.analysis_pending = true;
                    }

                    self.editors.focused_pane = if pane == EditorPane::Secondary && !self.editors.split_open {
                        EditorPane::Primary
                    } else {
                        pane
                    };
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
            Message::DebounceTick => {
                const DEBOUNCE: Duration = Duration::from_millis(300);
                let now = Instant::now();

                if self.analysis_pending {
                    let should_run = self.editors.focused_tab_index()
                        .and_then(|i| self.editors.tabs.get(i))
                        .and_then(|tab| tab.last_edit)
                        .map(|t| now.duration_since(t) >= DEBOUNCE)
                        .unwrap_or(false);

                    if should_run {
                        self.analysis_pending = false;
                        if let Some(index) = self.editors.focused_tab_index() {
                            if let Some(tab) = self.editors.tabs.get_mut(index) {
                                tab.refresh_analysis();
                            }
                        }
                        self.present_focused_diagnostics();
                        self.editors.update_search_status();
                        return self.spawn_background_tasks();
                    }
                }
            }
            Message::CargoCheckReady(lines) => {
                self.bg_cargo_running = false;
                self.cargo_fallback = lines;
                self.refresh_open_tab_diagnostic_spans();
                self.present_focused_diagnostics();
                self.status = "Background diagnostics ready.".into();
            }
            Message::GitStatusReady(panel) => {
                self.bg_git_running = false;
                let keep_branch = self.git_ui.branch_input.clone();
                self.git_panel = panel;
                if keep_branch.trim().is_empty() {
                    self.git_ui.branch_input = self.git_panel.branch_name.clone();
                }
                self.status = "Git status updated.".into();
            }
            Message::LspDiagnosticsReady(items) => {
                self.bg_lsp_running = false;
                self.lsp_panel.diagnostics = items;
                lsp_client::enrich_with_fallback(&mut self.lsp_panel, &self.cargo_fallback);
                self.status = "LSP diagnostics ready.".into();
            }
        }
        Task::none()
    }
}
