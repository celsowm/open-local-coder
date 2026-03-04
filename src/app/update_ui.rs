use super::*;

impl ForgeCode {
    pub(super) fn handle_ui_message(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::ToggleTerminal => {
                self.terminal_open = !self.terminal_open;
                self.status = if self.terminal_open {
                    "Terminal opened.".into()
                } else {
                    "Terminal hidden.".into()
                };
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
            _ => {}
        }
        Task::none()
    }
}
