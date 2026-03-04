#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommandId {
    NewFile,
    SaveFile,
    ReloadWorkspace,
    ToggleExplorer,
    ToggleInspector,
    ToggleTerminal,
    ToggleSplit,
    FocusPrimary,
    FocusSecondary,
    GrowPrimary,
    GrowSecondary,
    RefreshRustTooling,
    ClearTerminal,
    RestartTerminal,
    ConnectLsp,
    DisconnectLsp,
    HoverAtCursor,
    DefinitionAtCursor,
    RefreshLspDiagnostics,
    RefreshGit,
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
}

#[derive(Debug, Clone)]
pub struct PaletteCommand {
    pub id: CommandId,
    pub label: String,
    pub detail: &'static str,
}

pub fn commands(
    split_enabled: bool,
    terminal_open: bool,
    explorer_visible: bool,
    inspector_visible: bool,
    lsp_connected: bool,
    git_ready: bool,
) -> Vec<PaletteCommand> {
    let mut items = vec![
        PaletteCommand {
            id: CommandId::NewFile,
            label: "New file".into(),
            detail: "Create a new scratch buffer",
        },
        PaletteCommand {
            id: CommandId::SaveFile,
            label: "Save focused file".into(),
            detail: "Write the focused buffer to disk",
        },
        PaletteCommand {
            id: CommandId::ReloadWorkspace,
            label: "Reload workspace".into(),
            detail: "Rescan the current folder tree",
        },
        PaletteCommand {
            id: CommandId::ToggleExplorer,
            label: if explorer_visible {
                "Hide explorer".into()
            } else {
                "Show explorer".into()
            },
            detail: "Toggle the left workspace panel",
        },
        PaletteCommand {
            id: CommandId::ToggleInspector,
            label: if inspector_visible {
                "Hide inspector".into()
            } else {
                "Show inspector".into()
            },
            detail: "Toggle outline, diagnostics, tooling, and Git",
        },
        PaletteCommand {
            id: CommandId::ToggleTerminal,
            label: if terminal_open {
                "Hide terminal".into()
            } else {
                "Show terminal".into()
            },
            detail: "Toggle the embedded PTY terminal",
        },
        PaletteCommand {
            id: CommandId::ToggleSplit,
            label: if split_enabled {
                "Close split pane".into()
            } else {
                "Open split pane".into()
            },
            detail: "Toggle the secondary editor surface",
        },
        PaletteCommand {
            id: CommandId::FocusPrimary,
            label: "Focus primary pane".into(),
            detail: "Route open-tab actions to the primary pane",
        },
        PaletteCommand {
            id: CommandId::FocusSecondary,
            label: "Focus split pane".into(),
            detail: "Route open-tab actions to the secondary pane",
        },
        PaletteCommand {
            id: CommandId::GrowPrimary,
            label: "Widen primary pane".into(),
            detail: "Increase the weight of the primary editor pane",
        },
        PaletteCommand {
            id: CommandId::GrowSecondary,
            label: "Widen split pane".into(),
            detail: "Increase the weight of the secondary editor pane",
        },
        PaletteCommand {
            id: CommandId::RefreshRustTooling,
            label: "Refresh local diagnostics".into(),
            detail: "Refresh parser diagnostics, and cargo check when the file is Rust",
        },
        PaletteCommand {
            id: CommandId::ClearTerminal,
            label: "Clear terminal".into(),
            detail: "Clear the PTY output buffer",
        },
        PaletteCommand {
            id: CommandId::RestartTerminal,
            label: "Restart terminal".into(),
            detail: "Recreate the PTY shell in the workspace root",
        },
        PaletteCommand {
            id: CommandId::ConnectLsp,
            label: if lsp_connected {
                "Reconnect language server".into()
            } else {
                "Connect language server".into()
            },
            detail: "Start the language server for the focused file",
        },
        PaletteCommand {
            id: CommandId::DisconnectLsp,
            label: "Disconnect language server".into(),
            detail: "Stop the active language server session",
        },
        PaletteCommand {
            id: CommandId::HoverAtCursor,
            label: "Hover at cursor".into(),
            detail: "Send textDocument/hover through the live client",
        },
        PaletteCommand {
            id: CommandId::DefinitionAtCursor,
            label: "Go to definition".into(),
            detail: "Send textDocument/definition through the live client",
        },
        PaletteCommand {
            id: CommandId::RefreshLspDiagnostics,
            label: "Refresh LSP diagnostics".into(),
            detail: "Send textDocument/diagnostic for the focused buffer",
        },
        PaletteCommand {
            id: CommandId::RefreshGit,
            label: if git_ready {
                "Refresh Git status".into()
            } else {
                "Discover Git repository".into()
            },
            detail: "Rescan branch, status, commits, and diff preview",
        },
        PaletteCommand {
            id: CommandId::StageAllGit,
            label: "Git stage all".into(),
            detail: "Stage every detected change",
        },
        PaletteCommand {
            id: CommandId::UnstageAllGit,
            label: "Git unstage all".into(),
            detail: "Reset the index back to HEAD",
        },
        PaletteCommand {
            id: CommandId::CommitGit,
            label: "Git commit".into(),
            detail: "Commit current staged + unstaged changes using the commit box",
        },
        PaletteCommand {
            id: CommandId::CheckoutGitBranch,
            label: "Git checkout branch".into(),
            detail: "Checkout the branch typed in the branch box",
        },
        PaletteCommand {
            id: CommandId::CreateGitBranch,
            label: "Git create/switch branch".into(),
            detail: "Create a branch from HEAD and switch to it",
        },
    ];

    if git_ready {
        items.extend([
            PaletteCommand {
                id: CommandId::StageFocusedGit,
                label: "Git stage focused file".into(),
                detail: "Stage only the currently focused file",
            },
            PaletteCommand {
                id: CommandId::UnstageFocusedGit,
                label: "Git unstage focused file".into(),
                detail: "Unstage only the currently focused file",
            },
            PaletteCommand {
                id: CommandId::DiscardFocusedGit,
                label: "Git discard focused file".into(),
                detail: "Restore the focused file back to HEAD (or remove if untracked)",
            },
            PaletteCommand {
                id: CommandId::PreviewMergeGit,
                label: "Git preview merge".into(),
                detail: "Preview what HEAD...branch would bring in",
            },
            PaletteCommand {
                id: CommandId::PreviewRebaseGit,
                label: "Git preview rebase".into(),
                detail: "Preview which local commits would replay onto the typed branch",
            },
        ]);
    }

    items
}

pub fn filter(commands: Vec<PaletteCommand>, query: &str) -> Vec<PaletteCommand> {
    let query = query.trim().to_ascii_lowercase();

    if query.is_empty() {
        return commands;
    }

    commands
        .into_iter()
        .filter(|command| {
            command.label.to_ascii_lowercase().contains(&query)
                || command.detail.to_ascii_lowercase().contains(&query)
        })
        .collect()
}
