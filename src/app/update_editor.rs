use std::time::{Duration, Instant};

use super::*;

impl ForgeCode {
    pub(super) fn handle_editor_message(&mut self, message: Message) -> Task<Message> {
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
                self.editors.focused_pane =
                    if pane == EditorPane::Secondary && !self.editors.split_open {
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
                self.editors.secondary_weight =
                    self.editors.secondary_weight.saturating_sub(1).max(1);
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
            Message::FindQueryChanged(value) => {
                self.editors.find_query = value;
                if self.editors.find_query.trim().is_empty() {
                    self.editors.find_index = 0;
                    self.status = "Search cleared.".into();
                } else {
                    let last = self
                        .focused_tab()
                        .map(|tab| {
                            tab.search_hits(&self.editors.find_query)
                                .len()
                                .saturating_sub(1)
                        })
                        .unwrap_or(0);
                    self.editors.find_index = last;
                    self.status = self.editors.move_search(SearchDirection::Forward);
                }
            }
            Message::FindNext => self.status = self.editors.move_search(SearchDirection::Forward),
            Message::FindPrevious => {
                self.status = self.editors.move_search(SearchDirection::Backward)
            }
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

                    self.editors.focused_pane =
                        if pane == EditorPane::Secondary && !self.editors.split_open {
                            EditorPane::Primary
                        } else {
                            pane
                        };
                }
            }
            Message::OpenRecentWorkspace(index) => self.open_recent_workspace(index),
            Message::DebounceTick => {
                const DEBOUNCE: Duration = Duration::from_millis(300);
                let now = Instant::now();
                let follow_up = self.schedule_auto_lsp_bootstrap();

                if self.analysis_pending {
                    let should_run = self
                        .editors
                        .focused_tab_index()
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
                        let background = self.spawn_background_tasks();
                        return Task::batch(vec![background, follow_up]);
                    }
                }
                return follow_up;
            }
            Message::CargoCheckReady(lines) => {
                self.bg_cargo_running = false;
                self.cargo_fallback = lines;
                self.refresh_open_tab_diagnostic_spans();
                self.present_focused_diagnostics();
                self.status = "Background diagnostics ready.".into();
            }
            Message::LspDiagnosticsReady(items) => {
                self.bg_lsp_running = false;
                self.lsp_panel.diagnostics = items;
                lsp_client::enrich_with_fallback(&mut self.lsp_panel, &self.cargo_fallback);
                self.status = "LSP diagnostics ready.".into();
            }
            Message::ToolchainEnsureRequested(kind) => {
                return self.handle_toolchain_requested(kind);
            }
            Message::ToolchainEnsureReady { kind, result } => {
                return self.handle_toolchain_ready(kind, result);
            }
            Message::AutoLspConnectRequested(path) => {
                return self.auto_connect_lsp_for_path(path);
            }
            Message::AutoLspConnectResult { key, result } => match result {
                Ok(message) => self.status = message,
                Err(error) => {
                    self.status = format!("LSP setup failed, using local diagnostics. {error}");
                    self.lsp_panel.notes.push(format!("{key}: {error}"));
                    self.present_focused_diagnostics();
                }
            },
            _ => {}
        }
        Task::none()
    }
}
