use std::collections::{HashMap, HashSet};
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
use crate::lsp_toolchain::{self, LanguageKind, ToolchainReady, ToolchainState};
use crate::palette::{self, CommandId};
use crate::settings::{self, AppSettings};
use crate::terminal_pty::TerminalState;
use crate::theme;
use crate::workspace;

mod command_ops;
mod editor_ops;
mod git_ops;
mod lsp_ops;
mod ui;
mod update_editor;
mod update_git;
mod update_ui;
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
    ToolchainEnsureRequested(LanguageKind),
    ToolchainEnsureReady {
        kind: LanguageKind,
        result: Result<ToolchainReady, String>,
    },
    AutoLspConnectRequested(PathBuf),
    AutoLspConnectResult {
        key: String,
        result: Result<String, String>,
    },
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
    toolchain_state: ToolchainState,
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
    settings: AppSettings,
    auto_lsp_enabled: bool,
    pending_toolchain_jobs: HashSet<LanguageKind>,
    toolchain_retry_after: HashMap<LanguageKind, Instant>,
    bg_cargo_running: bool,
    bg_git_running: bool,
    bg_lsp_running: bool,
}

impl Default for ForgeCode {
    fn default() -> Self {
        let settings = settings::load_settings();
        let workspace = crate::workspace::default_state();
        let workspace_root = workspace.primary_root.clone();
        let git_service: Box<dyn crate::git_panel::GitService> =
            Box::new(crate::git_panel::RealGitService);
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
            toolchain_state: ToolchainState::default(),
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
            auto_lsp_enabled: settings.auto_lsp_enabled,
            settings,
            pending_toolchain_jobs: HashSet::new(),
            toolchain_retry_after: HashMap::new(),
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
        iced::stream::channel(
            1,
            |mut output: iced::futures::channel::mpsc::Sender<Message>| async move {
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
            },
        )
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
            Message::RefreshGit
            | Message::GitCommitMessageChanged(_)
            | Message::GitBranchInputChanged(_)
            | Message::StageAllGit
            | Message::UnstageAllGit
            | Message::CommitGit
            | Message::CheckoutGitBranch
            | Message::CreateGitBranch
            | Message::StageFocusedGit
            | Message::UnstageFocusedGit
            | Message::DiscardFocusedGit
            | Message::PreviewMergeGit
            | Message::PreviewRebaseGit
            | Message::OpenGitItem(_)
            | Message::OpenGitConflict(_)
            | Message::SelectStash(_)
            | Message::GitStashMessageChanged(_)
            | Message::GitCherryPickChanged(_)
            | Message::StashSave
            | Message::StashPop
            | Message::StashApply
            | Message::StashDrop
            | Message::CherryPick
            | Message::GitStatusReady(_) => self.handle_git_message(message),
            Message::ToggleTerminal
            | Message::TogglePalette
            | Message::ClosePalette
            | Message::PaletteQueryChanged(_)
            | Message::RunFirstPaletteCommand
            | Message::ExecutePaletteCommand(_)
            | Message::TerminalInputChanged(_)
            | Message::RunTerminalCommand
            | Message::ClearTerminal
            | Message::RestartTerminal
            | Message::OpenMenu(_)
            | Message::CloseMenu
            | Message::ToggleRecentMenu
            | Message::RunMenuAction(_)
            | Message::SelectActivityPanel(_) => self.handle_ui_message(message),
            _ => self.handle_editor_message(message),
        }
    }
}
