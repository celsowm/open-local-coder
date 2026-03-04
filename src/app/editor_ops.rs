use super::*;

impl ForgeCode {
    pub(super) fn new_tab(&mut self) {
        let tab = DocumentTab::new_scratch(self.editors.next_scratch);
        self.editors.next_scratch += 1;

        self.editors.tabs.push(tab);
        let index = self.editors.tabs.len() - 1;
        self.assign_to_pane(self.editors.focused_pane, index);
        self.status = "Created a new tab.".to_string();
        self.refresh_live_diagnostics();
        self.refresh_git();
    }

    pub(super) fn open_file(&mut self, path: PathBuf) {
        if let Some(existing) = self
            .editors
            .tabs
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

    pub(super) fn save_focused(&mut self) {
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

    pub(super) fn close_tab(&mut self, index: usize) {
        if index >= self.editors.tabs.len() {
            return;
        }

        self.editors.tabs.remove(index);

        self.editors.primary_tab =
            remap_index(self.editors.primary_tab, index, self.editors.tabs.len());
        self.editors.secondary_tab =
            remap_index(self.editors.secondary_tab, index, self.editors.tabs.len());

        if self.editors.tabs.is_empty() {
            self.editors.primary_tab = None;
            self.editors.secondary_tab = None;
        }

        self.refresh_git();
        self.status = "Closed tab.".to_string();
        self.refresh_live_diagnostics();
    }

    pub(super) fn assign_focused_tab(&mut self, index: usize) {
        self.assign_to_pane(self.editors.focused_pane, index);
    }

    pub(super) fn assign_to_pane(&mut self, pane: EditorPane, index: usize) {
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

    pub(super) fn focused_tab(&self) -> Option<&DocumentTab> {
        self.editors
            .tab_index_for_pane(self.editors.focused_pane)
            .and_then(|index| self.editors.tabs.get(index))
    }

    pub(super) fn focused_tab_snapshot(&self) -> Option<(PathBuf, String, usize, usize)> {
        let tab = self.focused_tab()?;
        let path = tab.resolved_path(&self.workspace_root);
        let text = tab.text();
        let (line, col) = tab.cursor_line_column();
        Some((path, text, line, col))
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
