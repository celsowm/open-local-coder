use iced::widget::{button, column, container, scrollable, text, text_input};
use iced::{Element, Length};

use crate::app::Message;
use crate::theme;
use crate::workspace::SearchResult;

pub fn view(query: &str, results: Vec<SearchResult>) -> Element<'_, Message> {
    let header = container(text("SEARCH").size(13))
        .padding([6, 12])
        .style(theme::sidebar_header_style)
        .width(Length::Fill);

    let search_box = text_input("Filter files across workspace...", query)
        .on_input(Message::SidebarSearchQueryChanged)
        .padding(8)
        .style(theme::text_input_style)
        .width(Length::Fill);

    let mut list = column![search_box].spacing(8).padding([8, 10]);

    if query.trim().is_empty() {
        list = list.push(text("Type to search files by name or path.").size(13));
    } else if results.is_empty() {
        list = list.push(text("No matching files.").size(13));
    } else {
        for item in results {
            list = list.push(
                button(
                    column![
                        text(item.file_name).size(13),
                        text(format!("{}  ·  {}", item.root_name, item.relative_path)).size(11),
                    ]
                    .spacing(3),
                )
                .on_press(Message::OpenFile(item.path.clone()))
                .style(theme::explorer_button_style)
                .padding([8, 10])
                .width(Length::Fill),
            );
        }
    }

    column![
        header,
        container(scrollable(list))
            .width(Length::Fill)
            .height(Length::Fill)
            .style(theme::sidebar_style)
    ]
    .spacing(0)
    .width(Length::Fixed(320.0))
    .height(Length::Fill)
    .into()
}
