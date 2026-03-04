use super::*;

impl ForgeCode {
    pub(super) fn refresh_git(&mut self) {
        let focused_path = self
            .focused_tab()
            .map(|tab| tab.resolved_path(&self.workspace_root));
        let keep_branch = self.git_ui.branch_input.clone();
        self.git_panel = self
            .git_service
            .inspect(&self.workspace_root, focused_path.as_deref());

        if keep_branch.trim().is_empty() {
            self.git_ui.branch_input = self.git_panel.branch_name.clone();
        }

        if let Some(path) = focused_path.as_deref() {
            self.git_ui.file_log = self.git_service.file_history(&self.workspace_root, path, 8);
            self.git_ui.blame_preview = self.git_service.blame_file(&self.workspace_root, path, 10);
        } else {
            self.git_ui.file_log = vec!["Open a tracked file to preview Git history.".to_string()];
            self.git_ui.blame_preview =
                vec!["Open a tracked file to preview git blame.".to_string()];
        }
    }

    pub(super) fn stage_all_git(&mut self) {
        match self.git_service.stage_all(&self.workspace_root) {
            Ok(note) => {
                self.reload_workspace();
                self.refresh_git();
                self.status = note;
            }
            Err(error) => self.status = error,
        }
    }

    pub(super) fn unstage_all_git(&mut self) {
        match self.git_service.unstage_all(&self.workspace_root) {
            Ok(note) => {
                self.refresh_git();
                self.status = note;
            }
            Err(error) => self.status = error,
        }
    }

    pub(super) fn commit_git(&mut self) {
        match self
            .git_service
            .commit_all(&self.workspace_root, &self.git_ui.commit_message)
        {
            Ok(note) => {
                self.git_ui.commit_message.clear();
                self.reload_workspace();
                self.refresh_git();
                self.status = note;
            }
            Err(error) => self.status = error,
        }
    }

    pub(super) fn checkout_git_branch(&mut self) {
        match self
            .git_service
            .checkout_branch(&self.workspace_root, &self.git_ui.branch_input)
        {
            Ok(note) => {
                self.reload_workspace();
                self.refresh_git();
                self.status = note;
            }
            Err(error) => self.status = error,
        }
    }

    pub(super) fn create_git_branch(&mut self) {
        match self
            .git_service
            .create_and_checkout_branch(&self.workspace_root, &self.git_ui.branch_input)
        {
            Ok(note) => {
                self.reload_workspace();
                self.refresh_git();
                self.status = note;
            }
            Err(error) => self.status = error,
        }
    }

    pub(super) fn stage_focused_git(&mut self) {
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

    pub(super) fn unstage_focused_git(&mut self) {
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

    pub(super) fn discard_focused_git(&mut self) {
        let Some(path) = self
            .focused_tab()
            .map(|tab| tab.resolved_path(&self.workspace_root))
        else {
            self.status = "Open a file before discarding changes.".into();
            return;
        };

        match self
            .git_service
            .discard_path_changes(&self.workspace_root, &path)
        {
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

    pub(super) fn preview_merge_git(&mut self) {
        match self
            .git_service
            .merge_preview(&self.workspace_root, &self.git_ui.branch_input, 12)
        {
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

    pub(super) fn preview_rebase_git(&mut self) {
        match self
            .git_service
            .rebase_preview(&self.workspace_root, &self.git_ui.branch_input, 12)
        {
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

    pub(super) fn stash_save_git(&mut self) {
        match self
            .git_service
            .stash_save(&self.workspace_root, &self.git_ui.stash_message, true)
        {
            Ok(note) => {
                self.git_ui.stash_message.clear();
                self.reload_workspace();
                self.refresh_git();
                self.status = note;
            }
            Err(error) => self.status = error,
        }
    }

    pub(super) fn stash_pop_git(&mut self) {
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

    pub(super) fn stash_apply_git(&mut self) {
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

    pub(super) fn stash_drop_git(&mut self) {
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

    pub(super) fn cherry_pick_git(&mut self) {
        match self
            .git_service
            .cherry_pick(&self.workspace_root, &self.git_ui.cherry_pick)
        {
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
}
