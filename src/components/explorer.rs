use std::path::PathBuf;
use iced::widget::{button, column, container, scrollable, text, Column};
use iced::{Element, Length};
use crate::theme;
use crate::workspace::{self, FileEntry};
use crate::app::Message;

#[derive(Debug, Clone)]
pub struct Explorer {
    pub filter: String,
    pub entries: Vec<FileEntry>,
    pub visible: bool,
}

impl Explorer {
    pub fn new(root: &PathBuf) -> Self {
        Self {
            filter: String::new(),
            entries: workspace::scan_workspace(root, 6, 1000),
            visible: true,
        }
    }

    pub fn refresh(&mut self, root: &PathBuf) {
        self.entries = workspace::scan_workspace(root, 6, 1000);
    }

    pub fn view(&self) -> Element<'_, Message> {
        // Section header
        let header = container(
            iced::widget::row![
                text("EXPLORER").size(11),
            ]
            .padding([4, 10])
        )
        .style(theme::sidebar_header_style)
        .width(Length::Fill);

        let mut list = Column::new().spacing(1);

        for entry in workspace::filter_entries(&self.entries, &self.filter) {
            let indent_px = (entry.depth as u16) * 12;
            if entry.is_dir {
                list = list.push(
                    container(
                        text(format!("▸ {}", entry.name)).size(13)
                    )
                    .padding(iced::Padding { top: 3.0, bottom: 3.0, left: (indent_px + 6) as f32, right: 6.0 })
                    .width(Length::Fill)
                    .style(theme::sidebar_header_style)
                );
            } else {
                list = list.push(
                    button(
                        text(format!("{}", entry.name)).size(13)
                    )
                    .on_press(Message::OpenFile(entry.path.clone()))
                    .style(theme::explorer_button_style)
                    .padding(iced::Padding { top: 3.0, bottom: 3.0, left: (indent_px + 18) as f32, right: 6.0 })
                    .width(Length::Fill),
                );
            }
        }

        column![
            header,
            container(scrollable(list))
                .padding([4, 0])
                .width(Length::Fill)
                .height(Length::Fill)
                .style(theme::sidebar_style)
        ]
        .spacing(0)
        .width(Length::FillPortion(2))
        .height(Length::Fill)
        .into()
    }
}
