use std::time::{Duration, Instant};

use super::*;

impl ForgeCode {
    pub(super) fn connect_lsp(&mut self) {
        let Some(path) = self
            .focused_tab()
            .map(|tab| tab.resolved_path(&self.workspace_root))
        else {
            self.status = "Open a supported file before connecting a language server.".into();
            return;
        };

        if !lsp_client::file_ready(&path) {
            self.present_focused_diagnostics();
            self.status = format!(
                "Language server support is currently wired for {}.",
                lsp_client::supported_language_list()
            );
            return;
        }

        let Some(kind) = lsp_client::language_kind(&path) else {
            self.status = "No language server is configured for the focused file.".into();
            return;
        };

        let ready = if let Some(existing) = self.toolchain_state.get(kind) {
            existing.clone()
        } else {
            self.status = format!("Setting up {} language tools...", lsp_toolchain::language_name(kind));
            match lsp_toolchain::ensure_toolchain(kind, &self.settings) {
                Ok(ready) => {
                    self.toolchain_state.set(kind, ready.clone());
                    ready
                }
                Err(error) => {
                    self.status = format!("LSP setup failed, using local diagnostics. {error}");
                    self.present_focused_diagnostics();
                    return;
                }
            }
        };

        let key = ready.descriptor.display_name.to_string();
        if self.lsp_clients.contains_key(&key) {
            self.status = format!("{key} is already connected.");
            self.refresh_live_diagnostics();
            return;
        }

        match LanguageServerClient::start(&self.workspace_root, &path, &ready) {
            Ok((client, panel)) => {
                let server_name = client.server_label.clone();
                self.lsp_clients.insert(key, client);
                self.lsp_panel = panel;
                self.status = format!("LSP ready: {server_name}");
                self.refresh_live_diagnostics();
            }
            Err(error) => {
                self.lsp_panel = LspPanelState {
                    connected: false,
                    server_label: ready.descriptor.display_name.to_string(),
                    notes: vec![error.clone()],
                    hover_preview: None,
                    definition_preview: None,
                    diagnostics: Vec::new(),
                };
                self.status = format!("LSP setup failed, using local diagnostics. {error}");
            }
        }
    }

    pub(super) fn disconnect_lsp(&mut self) {
        let Some(path) = self
            .focused_tab()
            .map(|tab| tab.resolved_path(&self.workspace_root))
        else {
            self.status = "Open a supported file before disconnecting a language server.".into();
            return;
        };

        let Some(key) = lsp_client::server_label_for_path(&path).map(str::to_string) else {
            self.status = "No language server session is active for the focused file.".into();
            return;
        };

        let Some(mut client) = self.lsp_clients.remove(&key) else {
            self.status = "No language server session is active for the focused file.".into();
            return;
        };

        let server_name = client.server_label.clone();
        client.stop();
        self.lsp_panel.connected = false;
        self.lsp_panel
            .notes
            .push("LSP session stopped.".to_string());
        self.present_focused_diagnostics();
        self.status = format!("{server_name} disconnected.");
    }

    pub(super) fn hover_at_cursor(&mut self) {
        let Some((path, text, line, col)) = self.focused_tab_snapshot() else {
            self.status = "Open a file before requesting hover.".into();
            return;
        };

        if !lsp_client::file_ready(&path) {
            self.status = format!(
                "Hover is currently available for {}.",
                lsp_client::supported_language_list()
            );
            return;
        }

        let Some(key) = lsp_client::server_label_for_path(&path).map(str::to_string) else {
            self.status = "No language server is configured for the focused file.".into();
            return;
        };

        let Some(client) = self.lsp_clients.get_mut(&key) else {
            self.status = "Language server not connected yet for this file.".into();
            return;
        };

        if !client.supports_path(&path) {
            let target = lsp_client::language_name(&path).unwrap_or("this file type");
            self.status = format!(
                "The connected server targets {}. Reconnect for {target}.",
                client.language_label()
            );
            return;
        }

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

    pub(super) fn definition_at_cursor(&mut self) {
        let Some((path, text, line, col)) = self.focused_tab_snapshot() else {
            self.status = "Open a file before requesting goto-definition.".into();
            return;
        };

        if !lsp_client::file_ready(&path) {
            self.status = format!(
                "Go to definition is currently available for {}.",
                lsp_client::supported_language_list()
            );
            return;
        }

        let Some(key) = lsp_client::server_label_for_path(&path).map(str::to_string) else {
            self.status = "No language server is configured for the focused file.".into();
            return;
        };

        let Some(client) = self.lsp_clients.get_mut(&key) else {
            self.status = "Language server not connected yet for this file.".into();
            return;
        };

        if !client.supports_path(&path) {
            let target = lsp_client::language_name(&path).unwrap_or("this file type");
            self.status = format!(
                "The connected server targets {}. Reconnect for {target}.",
                client.language_label()
            );
            return;
        }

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

    pub(super) fn refresh_live_diagnostics(&mut self) {
        let Some((path, text, _, _)) = self.focused_tab_snapshot() else {
            self.cargo_fallback.clear();
            self.lsp_panel.diagnostics.clear();
            return;
        };

        if !lsp_client::file_ready(&path) {
            self.cargo_fallback.clear();
            self.refresh_open_tab_diagnostic_spans();
            self.present_focused_diagnostics();
            return;
        }

        if self.focused_tab_uses_rust_tooling() {
            self.cargo_fallback = workspace::cargo_check_lines(&self.workspace_root, 12);
        } else {
            self.cargo_fallback.clear();
        }
        self.refresh_open_tab_diagnostic_spans();

        let Some(key) = lsp_client::server_label_for_path(&path).map(str::to_string) else {
            self.present_focused_diagnostics();
            return;
        };

        if let Some(client) = self.lsp_clients.get_mut(&key) {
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
            self.present_focused_diagnostics();
        }
    }

    pub(super) fn schedule_auto_lsp_bootstrap(&mut self) -> Task<Message> {
        if !self.auto_lsp_enabled {
            return Task::none();
        }

        let Some(path) = self
            .focused_tab()
            .map(|tab| tab.resolved_path(&self.workspace_root))
        else {
            return Task::none();
        };

        let Some(kind) = lsp_client::language_kind(&path) else {
            return Task::none();
        };

        if self.active_lsp_matches_focused_tab() {
            return Task::none();
        }

        if self.pending_toolchain_jobs.contains(&kind) {
            return Task::none();
        }

        if let Some(next_try) = self.toolchain_retry_after.get(&kind) {
            if Instant::now() < *next_try {
                return Task::none();
            }
        }

        if self.toolchain_state.get(kind).is_some() {
            return Task::done(Message::AutoLspConnectRequested(path));
        }

        Task::done(Message::ToolchainEnsureRequested(kind))
    }

    pub(super) fn handle_toolchain_requested(&mut self, kind: LanguageKind) -> Task<Message> {
        if self.pending_toolchain_jobs.contains(&kind) {
            return Task::none();
        }

        self.pending_toolchain_jobs.insert(kind);
        self.status = format!(
            "Setting up {} language tools...",
            lsp_toolchain::language_name(kind)
        );

        let settings = self.settings.clone();
        Task::perform(
            async move {
                let (tx, rx) = iced::futures::channel::oneshot::channel();
                std::thread::spawn(move || {
                    let result = lsp_toolchain::ensure_toolchain(kind, &settings);
                    let _ = tx.send(result);
                });
                rx.await.unwrap_or_else(|_| Err("toolchain task failed".to_string()))
            },
            move |result| Message::ToolchainEnsureReady { kind, result },
        )
    }

    pub(super) fn handle_toolchain_ready(
        &mut self,
        kind: LanguageKind,
        result: Result<ToolchainReady, String>,
    ) -> Task<Message> {
        self.pending_toolchain_jobs.remove(&kind);

        match result {
            Ok(ready) => {
                self.toolchain_retry_after.remove(&kind);
                self.toolchain_state.set(kind, ready.clone());
                self.status = format!("{} tools ready.", ready.descriptor.display_name);

                let Some(path) = self
                    .focused_tab()
                    .map(|tab| tab.resolved_path(&self.workspace_root))
                else {
                    return Task::none();
                };

                if lsp_client::language_kind(&path) == Some(kind) {
                    return Task::done(Message::AutoLspConnectRequested(path));
                }

                Task::none()
            }
            Err(error) => {
                self.toolchain_retry_after
                    .insert(kind, Instant::now() + Duration::from_secs(15));
                self.status = format!("LSP setup failed, using local diagnostics. {error}");
                self.lsp_panel.notes.push(format!(
                    "{} setup failed: {error}",
                    lsp_toolchain::language_name(kind)
                ));
                self.present_focused_diagnostics();
                Task::none()
            }
        }
    }

    pub(super) fn auto_connect_lsp_for_path(&mut self, path: PathBuf) -> Task<Message> {
        let Some(kind) = lsp_client::language_kind(&path) else {
            return Task::none();
        };

        let Some(ready) = self.toolchain_state.get(kind).cloned() else {
            return Task::done(Message::ToolchainEnsureRequested(kind));
        };

        let key = ready.descriptor.display_name.to_string();
        if self.lsp_clients.contains_key(&key) {
            self.refresh_live_diagnostics();
            return Task::done(Message::AutoLspConnectResult {
                key,
                result: Ok("already connected".to_string()),
            });
        }

        match LanguageServerClient::start(&self.workspace_root, &path, &ready) {
            Ok((client, panel)) => {
                let label = client.server_label.clone();
                self.lsp_clients.insert(key.clone(), client);
                self.lsp_panel = panel;
                self.refresh_live_diagnostics();
                Task::done(Message::AutoLspConnectResult {
                    key,
                    result: Ok(format!("LSP ready: {label}")),
                })
            }
            Err(error) => {
                self.present_focused_diagnostics();
                Task::done(Message::AutoLspConnectResult { key, result: Err(error) })
            }
        }
    }

    pub(super) fn focused_tab_uses_rust_tooling(&self) -> bool {
        self.focused_tab()
            .map(|tab| tab.resolved_path(&self.workspace_root))
            .as_deref()
            .map(lsp_client::rust_file_ready)
            .unwrap_or(false)
    }

    pub(super) fn active_lsp_matches_focused_tab(&self) -> bool {
        let Some(path) = self
            .focused_tab()
            .map(|tab| tab.resolved_path(&self.workspace_root))
        else {
            return false;
        };

        lsp_client::server_label_for_path(&path)
            .map(|key| self.lsp_clients.contains_key(key))
            .unwrap_or(false)
    }

    pub(super) fn focused_tab_local_diagnostics(&self) -> Vec<String> {
        let Some(tab) = self.focused_tab() else {
            return Vec::new();
        };

        if !tab.analysis.diagnostics.is_empty() {
            return tab.analysis.diagnostics.clone();
        }

        if !tab.analysis.hints.is_empty() {
            return tab.analysis.hints.clone();
        }

        vec![format!(
            "{} has no local diagnostics.",
            tab.analysis.language_label
        )]
    }

    pub(super) fn present_focused_diagnostics(&mut self) {
        if self.active_lsp_matches_focused_tab() {
            if let Some(path) = self
                .focused_tab()
                .map(|tab| tab.resolved_path(&self.workspace_root))
            {
                if let Some(label) = lsp_client::server_label_for_path(&path) {
                    self.lsp_panel.connected = true;
                    self.lsp_panel.server_label = label.to_string();
                }
            }
            return;
        }

        self.lsp_panel.connected = false;
        self.lsp_panel.server_label = "local parser".to_string();
        self.lsp_panel.diagnostics =
            if self.focused_tab_uses_rust_tooling() && !self.cargo_fallback.is_empty() {
                self.cargo_fallback.clone()
            } else {
                self.focused_tab_local_diagnostics()
            };
    }

    pub(super) fn refresh_open_tab_diagnostic_spans(&mut self) {
        for tab in &mut self.editors.tabs {
            tab.refresh_diagnostic_spans(&self.workspace_root, &self.cargo_fallback);
        }
    }
}
