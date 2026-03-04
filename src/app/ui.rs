use super::*;

impl ForgeCode {
    pub(super) fn view(&self) -> Element<'_, Message> {
        let top_bar = menu_bar::view(
            self.open_menu,
            self.recent_menu_open,
            &self.recent_workspaces,
        );
        let utility_bar = self.utility_strip();

        let sidebar = match self.active_panel {
            ActivityPanel::Explorer => self.explorer.view(),
            ActivityPanel::Search => {
                let results =
                    workspace::search_files(&self.explorer.roots, &self.sidebar_search_query, 200);
                search_panel::view(&self.sidebar_search_query, results)
            }
            ActivityPanel::SourceControl => self.source_control_view(),
        };

        let content_row = row![
            activity_bar::view(self.active_panel),
            sidebar,
            self.editors.view(self.editor_find_visible)
        ]
        .spacing(0)
        .height(Length::Fill);

        let terminal_panel = if self.terminal_open {
            self.terminal_view()
        } else {
            container(text("")).height(Length::Shrink).into()
        };

        let palette_panel = if self.palette_open {
            self.palette_view()
        } else {
            container(text("")).height(Length::Shrink).into()
        };

        let lsp_label = if self.lsp_panel.connected {
            "LSP"
        } else {
            "LSP offline"
        };
        let branch_label = if self.git_panel.repo_found {
            format!(" {}", self.git_panel.branch_name)
        } else {
            "no git".to_string()
        };
        let workspace_label = if self.workspace.folders.len() > 1 {
            format!(
                "{} ({} roots)",
                self.workspace.display_name,
                self.workspace.folders.len()
            )
        } else {
            self.workspace.display_name.clone()
        };
        let status_bar =
            container(
                row![
                    text(workspace_label).size(13),
                    text("  │  ").size(13),
                    text(branch_label).size(13),
                    text("  │  ").size(13),
                    text(lsp_label).size(13),
                    text("  │  ").size(13),
                    text(self.editors.active_status_label(
                        self.git_panel.repo_found,
                        &self.git_panel.branch_name
                    ))
                    .size(13),
                    text("  │  ").size(13),
                    text(self.editors.find_status_text()).size(13),
                    text("  │  ").size(13),
                    text(&self.status).size(13),
                ]
                .spacing(0),
            )
            .padding([5, 12])
            .style(theme::status_bar_style)
            .width(Length::Fill);

        let rest = iced::widget::column![
            utility_bar,
            palette_panel,
            content_row,
            terminal_panel,
            status_bar
        ];
        let rest: Element<'_, Message> = if self.open_menu.is_some() {
            mouse_area(rest).on_press(Message::CloseMenu).into()
        } else {
            rest.into()
        };

        container(iced::widget::column![top_bar, rest])
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::app_background_style)
            .into()
    }

    pub(super) fn utility_strip(&self) -> Element<'_, Message> {
        let source_label = match self.workspace.kind {
            workspace::WorkspaceKind::Folder => "folder".to_string(),
            workspace::WorkspaceKind::WorkspaceFile => self
                .workspace
                .source_path
                .as_ref()
                .and_then(|path| path.file_name().and_then(|name| name.to_str()))
                .map(|name| format!("workspace: {name}"))
                .unwrap_or_else(|| "workspace file".to_string()),
        };
        let primary_path = compact_path(&self.workspace_root, 56);
        let primary_line = if self.workspace.folders.len() > 1 {
            format!(
                "{} · {} folders",
                self.workspace.display_name,
                self.workspace.folders.len()
            )
        } else {
            self.workspace.display_name.clone()
        };
        let secondary_line = format!("{source_label} · {primary_path}");

        container(
            row![
                icon(IconName::FolderOpen, 16.0, theme::palette().text_muted),
                container(
                    iced::widget::column![
                        text(primary_line).size(13),
                        text(secondary_line).size(11),
                    ]
                    .spacing(2)
                )
                .width(Length::Fill),
                button(
                    row![
                        icon(IconName::FolderOpen, 14.0, theme::palette().text_white),
                        text("Open").size(12),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center)
                )
                .on_press(Message::RunMenuAction(MenuAction::OpenFolder))
                .style(theme::toolbar_button_style)
                .padding([6, 10]),
                button(
                    row![
                        icon(IconName::Palette, 14.0, theme::palette().text_white),
                        text("Palette").size(12),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center)
                )
                .on_press(Message::TogglePalette)
                .style(theme::toolbar_button_style)
                .padding([6, 10]),
                button(
                    row![
                        icon(IconName::Terminal, 14.0, theme::palette().text_white),
                        text(if self.terminal_open {
                            "Hide Terminal"
                        } else {
                            "Show Terminal"
                        })
                        .size(12),
                    ]
                    .spacing(6)
                    .align_y(Alignment::Center)
                )
                .on_press(Message::ToggleTerminal)
                .style(theme::toolbar_button_style)
                .padding([6, 10]),
            ]
            .spacing(10)
            .align_y(Alignment::Center),
        )
        .padding([8, 12])
        .width(Length::Fill)
        .style(theme::utility_strip_style)
        .into()
    }

    pub(super) fn source_control_view(&self) -> Element<'_, Message> {
        let header = container(text("SOURCE CONTROL").size(13))
            .padding([6, 12])
            .style(theme::sidebar_header_style)
            .width(Length::Fill);
        let primary_name = self
            .workspace
            .folders
            .first()
            .map(|folder| folder.name.as_str());

        iced::widget::column![
            header,
            container(scrollable(self.git_ui.view_sidebar_section(
                &self.git_panel,
                primary_name,
                self.workspace.folders.len() > 1,
            )))
            .padding([8, 10])
            .width(Length::Fixed(320.0))
            .height(Length::Fill)
            .style(theme::sidebar_style)
        ]
        .spacing(0)
        .width(Length::Fixed(320.0))
        .height(Length::Fill)
        .into()
    }

    pub(super) fn terminal_view(&self) -> Element<'_, Message> {
        let term_header = container(
            row![
                text("TERMINAL · PTY").size(13),
                button("Restart")
                    .on_press(Message::RestartTerminal)
                    .style(theme::toolbar_button_style)
                    .padding([4, 10]),
                button("Clear")
                    .on_press(Message::ClearTerminal)
                    .style(theme::toolbar_button_style)
                    .padding([4, 10]),
            ]
            .spacing(8),
        )
        .padding([6, 12])
        .style(theme::panel_header_style)
        .width(Length::Fill);

        let mut output = Column::new().spacing(4).padding([8, 10]);
        for line in &self.terminal.lines {
            output = output.push(text(line.clone()).size(13));
        }

        let input_row = row![
            text("❯ ").size(13),
            text_input("", &self.terminal.input)
                .on_input(Message::TerminalInputChanged)
                .padding([5, 8])
                .style(theme::text_input_style)
                .width(Length::Fill),
            button("Run")
                .on_press(Message::RunTerminalCommand)
                .style(theme::accent_button_style)
                .padding([6, 14]),
        ]
        .spacing(8)
        .padding([8, 10]);

        container(
            iced::widget::column![
                term_header,
                scrollable(output).height(Length::Fixed(156.0)),
                input_row,
            ]
            .spacing(0),
        )
        .height(Length::Fixed(240.0))
        .width(Length::Fill)
        .style(theme::terminal_style)
        .into()
    }

    pub(super) fn palette_view(&self) -> Element<'_, Message> {
        let mut panel = Column::new().spacing(4);

        panel = panel.push(
            text_input("⌘  Type a command…", &self.palette_query)
                .on_input(Message::PaletteQueryChanged)
                .padding(10)
                .style(theme::text_input_style)
                .width(Length::Fill),
        );

        for command in self.palette_matches().into_iter().take(10) {
            let label = command.label.clone();
            let detail = command.detail;
            panel = panel.push(
                button(
                    row![text(label).size(14), text(format!(" — {detail}")).size(12),].spacing(0),
                )
                .on_press(Message::ExecutePaletteCommand(command.id))
                .style(theme::palette_item_style)
                .padding([6u16, 12u16])
                .width(Length::Fill),
            );
        }

        panel = panel.push(
            row![
                button("↵ Run first")
                    .on_press(Message::RunFirstPaletteCommand)
                    .style(theme::accent_button_style),
                button("✕ Close")
                    .on_press(Message::ClosePalette)
                    .style(theme::toolbar_button_style),
            ]
            .spacing(8)
            .padding([6, 0]),
        );

        container(container(panel).padding(10).style(theme::palette_style))
            .width(Length::Fill)
            .padding([0, 200])
            .into()
    }
}

fn compact_path(path: &std::path::Path, max_chars: usize) -> String {
    let text = path.display().to_string();
    let total = text.chars().count();
    if total <= max_chars {
        return text;
    }

    let keep = max_chars.saturating_sub(3);
    let tail: String = text
        .chars()
        .rev()
        .take(keep)
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    format!("...{tail}")
}
