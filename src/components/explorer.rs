use iced::widget::{button, column, container, scrollable, text, text_input, Column};
use iced::{Element, Length};

use crate::app::Message;
use crate::theme;
use crate::workspace::{self, WorkspaceState, WorkspaceTree};

#[derive(Debug, Clone)]
pub struct Explorer {
    pub filter: String,
    pub roots: Vec<WorkspaceTree>,
}

impl Explorer {
    pub fn new(workspace: &WorkspaceState) -> Self {
        Self {
            filter: String::new(),
            roots: workspace::scan_workspace_folders(&workspace.folders, 6, 1000),
        }
    }

    pub fn refresh(&mut self, workspace: &WorkspaceState) {
        self.roots = workspace::scan_workspace_folders(&workspace.folders, 6, 1000);
    }

    pub fn view(&self) -> Element<'_, Message> {
        let header = container(text("EXPLORER").size(13))
            .padding([6, 12])
            .style(theme::sidebar_header_style)
            .width(Length::Fill);

        let filter_input = text_input("Filter files...", &self.filter)
            .on_input(Message::ExplorerFilterChanged)
            .padding(8)
            .style(theme::text_input_style)
            .width(Length::Fill);

        let mut list = Column::new().spacing(8).push(filter_input);

        for root in &self.roots {
            list = list.push(
                container(text(root.folder.name.clone()).size(13))
                    .padding([6, 8])
                    .style(theme::panel_header_style)
                    .width(Length::Fill),
            );

            let filtered = workspace::filter_entries(&root.entries, &self.filter);
            if filtered.is_empty() {
                list = list.push(text("No matching files in this root.").size(12));
                continue;
            }

            for entry in filtered {
                let indent_px = (entry.depth as u16) * 12;
                if entry.is_dir {
                    list = list.push(
                        container(text(format!("▸ {}", entry.name)).size(13))
                            .padding(iced::Padding {
                                top: 4.0,
                                bottom: 4.0,
                                left: (indent_px + 8) as f32,
                                right: 8.0,
                            })
                            .width(Length::Fill)
                            .style(theme::sidebar_header_style),
                    );
                } else {
                    list = list.push(
                        button(text(entry.name.clone()).size(13))
                            .on_press(Message::OpenFile(entry.path.clone()))
                            .style(theme::explorer_button_style)
                            .padding(iced::Padding {
                                top: 5.0,
                                bottom: 5.0,
                                left: (indent_px + 20) as f32,
                                right: 8.0,
                            })
                            .width(Length::Fill),
                    );
                }
            }
        }

        column![
            header,
            container(scrollable(list).width(Length::Fill))
                .padding([8, 6])
                .width(Length::Fill)
                .height(Length::Fill)
                .style(theme::sidebar_style)
        ]
        .spacing(0)
        .width(Length::Fixed(320.0))
        .height(Length::Fill)
        .into()
    }
}
