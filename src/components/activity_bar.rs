use iced::widget::{button, column, container};
use iced::{Element, Length};

use crate::app::{ActivityPanel, Message};
use crate::components::icons::{icon, IconName};
use crate::theme;

pub fn view(active_panel: ActivityPanel) -> Element<'static, Message> {
    let buttons = [
        (ActivityPanel::Explorer, IconName::Files),
        (ActivityPanel::Search, IconName::Search),
        (ActivityPanel::SourceControl, IconName::SourceControl),
    ]
    .into_iter()
    .fold(
        column!().spacing(8).padding([10, 0]),
        |column, (panel, icon_name)| {
            let active = panel == active_panel;
            let color = if active {
                theme::palette().text_white
            } else {
                theme::palette().text_muted
            };

            column.push(
                button(icon(icon_name, 20.0, color))
                    .on_press(Message::SelectActivityPanel(panel))
                    .style(if active {
                        theme::activity_button_active_style
                    } else {
                        theme::activity_button_style
                    })
                    .padding([12, 14])
                    .width(Length::Fill),
            )
        },
    );

    container(buttons)
        .width(Length::Fixed(58.0))
        .height(Length::Fill)
        .style(theme::activity_bar_style)
        .into()
}
