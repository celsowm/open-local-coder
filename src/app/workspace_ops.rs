use super::*;

impl ForgeCode {
    pub(super) fn run_menu_action(&mut self, action: MenuAction) {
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
            MenuAction::FindNext => {
                self.status = self.editors.move_search(SearchDirection::Forward)
            }
            MenuAction::FindPrevious => {
                self.status = self.editors.move_search(SearchDirection::Backward)
            }
            MenuAction::TogglePalette => {
                self.palette_open = true;
                self.palette_query.clear();
            }
            MenuAction::ToggleSplit => {
                let _ = self.update(Message::ToggleSplit);
            }
            MenuAction::FocusPrimary => self.editors.focused_pane = EditorPane::Primary,
            MenuAction::FocusSecondary => {
                if self.editors.split_open {
                    self.editors.focused_pane = EditorPane::Secondary;
                }
            }
            MenuAction::WidenPrimary => {
                let _ = self.update(Message::WidenPrimary);
            }
            MenuAction::WidenSecondary => {
                let _ = self.update(Message::WidenSecondary);
            }
            MenuAction::ShowExplorer => self.active_panel = ActivityPanel::Explorer,
            MenuAction::ShowSearch => self.active_panel = ActivityPanel::Search,
            MenuAction::ShowSourceControl => self.active_panel = ActivityPanel::SourceControl,
            MenuAction::ToggleTerminal => {
                let _ = self.update(Message::ToggleTerminal);
            }
            MenuAction::RunTerminalCommand => {
                let _ = self.update(Message::RunTerminalCommand);
            }
            MenuAction::ClearTerminal => self.terminal.clear(),
            MenuAction::RestartTerminal => self.terminal.restart(&self.workspace_root),
            MenuAction::ConnectLsp => self.connect_lsp(),
            MenuAction::DisconnectLsp => self.disconnect_lsp(),
            MenuAction::RefreshDiagnostics => self.refresh_live_diagnostics(),
        }
    }

    pub(super) fn open_folder_dialog(&mut self) {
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

    pub(super) fn open_workspace_file_dialog(&mut self) {
        let Some(path) = FileDialog::new()
            .add_filter("VS Code Workspace", &["code-workspace", "json"])
            .pick_file()
        else {
            self.status = "Open workspace canceled.".into();
            return;
        };

        match workspace::load_workspace_file(&path) {
            Ok((state, warnings)) => {
                self.apply_workspace(
                    state,
                    workspace::WorkspaceKind::WorkspaceFile,
                    path,
                    warnings,
                );
            }
            Err(error) => self.status = error,
        }
    }

    pub(super) fn open_recent_workspace(&mut self, index: usize) {
        let Some(item) = self.recent_workspaces.get(index).cloned() else {
            self.status = "Recent workspace was not found.".into();
            return;
        };

        if !item.path.exists() {
            self.recent_workspaces
                .retain(|entry| entry.path != item.path);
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
            workspace::WorkspaceKind::WorkspaceFile => {
                match workspace::load_workspace_file(&item.path) {
                    Ok((state, warnings)) => {
                        self.apply_workspace(
                            state,
                            workspace::WorkspaceKind::WorkspaceFile,
                            item.path,
                            warnings,
                        );
                    }
                    Err(error) => self.status = error,
                }
            }
        }
    }

    pub(super) fn apply_workspace(
        &mut self,
        workspace_state: workspace::WorkspaceState,
        recent_kind: workspace::WorkspaceKind,
        recent_path: PathBuf,
        warnings: Vec<String>,
    ) {
        self.stop_all_lsp_clients();
        self.toolchain_state.clear();
        self.pending_toolchain_jobs.clear();
        self.toolchain_retry_after.clear();
        self.workspace_root = workspace_state.primary_root.clone();
        self.workspace = workspace_state;
        self.reload_workspace();
        self.sidebar_search_query.clear();
        self.cargo_fallback.clear();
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
            format!(
                "Loaded workspace: {} ({})",
                self.workspace.display_name,
                warnings.join("; ")
            )
        };
    }

    pub(super) fn reload_workspace(&mut self) {
        self.explorer.refresh(&self.workspace);
    }

    pub(super) fn spawn_background_tasks(&mut self) -> Task<Message> {
        let mut tasks: Vec<Task<Message>> = Vec::new();

        if self.focused_tab_uses_rust_tooling() && !self.bg_cargo_running {
            self.bg_cargo_running = true;
            let root = self.workspace_root.clone();
            tasks.push(Task::perform(
                async move {
                    let (tx, rx) = iced::futures::channel::oneshot::channel();
                    std::thread::spawn(move || {
                        let result = workspace::cargo_check_lines(&root, 12);
                        let _ = tx.send(result);
                    });
                    rx.await
                        .unwrap_or_else(|_| vec!["cargo check task failed.".to_string()])
                },
                Message::CargoCheckReady,
            ));
        }

        if !self.bg_git_running {
            self.bg_git_running = true;
            let root = self.workspace_root.clone();
            tasks.push(Task::perform(
                async move {
                    let (tx, rx) = iced::futures::channel::oneshot::channel();
                    std::thread::spawn(move || {
                        let result = crate::git_panel::inspect(&root, None);
                        let _ = tx.send(result);
                    });
                    rx.await.unwrap_or_else(|_| GitPanelState::default())
                },
                Message::GitStatusReady,
            ));
        }

        if tasks.is_empty() {
            Task::none()
        } else {
            Task::batch(tasks)
        }
    }

    pub(super) fn stop_all_lsp_clients(&mut self) {
        for (_, mut client) in self.lsp_clients.drain() {
            client.stop();
        }
        self.lsp_panel.connected = false;
    }
}
