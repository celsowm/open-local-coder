use super::*;

impl ForgeCode {
    pub(super) fn palette_matches(&self) -> Vec<palette::PaletteCommand> {
        palette::filter(
            palette::commands(
                self.editors.split_open,
                self.terminal_open,
                self.active_panel == ActivityPanel::Explorer,
                false,
                self.active_lsp_matches_focused_tab(),
                self.git_panel.repo_found,
            ),
            &self.palette_query,
        )
    }

    pub(super) fn execute_command(&mut self, id: CommandId) {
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
                self.editors.secondary_weight =
                    self.editors.secondary_weight.saturating_sub(1).max(1);
            }
            CommandId::GrowSecondary => {
                self.editors.secondary_weight = (self.editors.secondary_weight + 1).min(9);
                self.editors.primary_weight = self.editors.primary_weight.saturating_sub(1).max(1);
            }
            CommandId::RefreshRustTooling => {
                if self.focused_tab_uses_rust_tooling() {
                    self.cargo_fallback = workspace::cargo_check_lines(&self.workspace_root, 12);
                    self.refresh_open_tab_diagnostic_spans();
                } else {
                    self.cargo_fallback.clear();
                }
                self.present_focused_diagnostics();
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
}
