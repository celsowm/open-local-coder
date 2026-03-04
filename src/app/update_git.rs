use super::*;

impl ForgeCode {
    pub(super) fn handle_git_message(&mut self, message: Message) -> Task<Message> {
        match message {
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
            Message::GitStatusReady(panel) => {
                self.bg_git_running = false;
                let keep_branch = self.git_ui.branch_input.clone();
                self.git_panel = panel;
                if keep_branch.trim().is_empty() {
                    self.git_ui.branch_input = self.git_panel.branch_name.clone();
                }
                self.status = "Git status updated.".into();
            }
            _ => {}
        }
        Task::none()
    }
}
