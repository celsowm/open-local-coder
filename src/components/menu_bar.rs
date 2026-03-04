use iced::widget::{button, column, container, row, text};
use iced::{Element, Length};

use crate::app::{MenuAction, Message, TopMenu};
use crate::theme;
use crate::workspace::{describe_recent, RecentWorkspace};

pub fn view(
    open_menu: Option<TopMenu>,
    recent_menu_open: bool,
    recent_workspaces: &[RecentWorkspace],
) -> Element<'static, Message> {
    let labels = [
        (TopMenu::File, "File"),
        (TopMenu::Edit, "Edit"),
        (TopMenu::Selection, "Selection"),
        (TopMenu::View, "View"),
        (TopMenu::Terminal, "Terminal"),
        (TopMenu::Help, "Help"),
    ];

    let row = labels.into_iter().fold(
        row!().spacing(4).padding([4, 10]),
        |row, (menu, label)| {
            row.push(
                button(text(label).size(15))
                    .on_press(Message::OpenMenu(menu))
                    .style(if Some(menu) == open_menu {
                        theme::menu_button_active_style
                    } else {
                        theme::menu_button_style
                    })
                    .padding([7, 12]),
            )
        },
    );

    let mut content = column![container(row).width(Length::Fill).style(theme::menu_bar_style)]
        .spacing(0)
        .width(Length::Fill);

    if let Some(menu) = open_menu {
        let items = dropdown_for(menu, recent_menu_open, recent_workspaces);
        content = content.push(
            container(
                row![
                    iced::widget::Space::new().width(Length::Fixed(menu_offset(menu))),
                    container(items)
                        .padding([4, 8])
                        .width(Length::Shrink)
                        .style(theme::menu_dropdown_style),
                ]
                .width(Length::Fill)
            )
            .width(Length::Fill),
        );
    }

    content.into()
}

fn dropdown_for(
    menu: TopMenu,
    recent_menu_open: bool,
    recent_workspaces: &[RecentWorkspace],
) -> Element<'static, Message> {
    let mut items = column!().spacing(2).padding(4);
    let actions: Vec<(String, Message)> = match menu {
        TopMenu::File => vec![
            ("New File".to_string(), Message::RunMenuAction(MenuAction::NewFile)),
            ("Save".to_string(), Message::RunMenuAction(MenuAction::Save)),
            (
                "Open Folder...".to_string(),
                Message::RunMenuAction(MenuAction::OpenFolder),
            ),
            (
                "Open Workspace from File...".to_string(),
                Message::RunMenuAction(MenuAction::OpenWorkspaceFile),
            ),
            (
                "Reload Workspace".to_string(),
                Message::RunMenuAction(MenuAction::ReloadWorkspace),
            ),
        ],
        TopMenu::Edit => vec![
            (
                "Find in File".to_string(),
                Message::RunMenuAction(MenuAction::ToggleEditorFind),
            ),
            (
                "Find Next".to_string(),
                Message::RunMenuAction(MenuAction::FindNext),
            ),
            (
                "Find Previous".to_string(),
                Message::RunMenuAction(MenuAction::FindPrevious),
            ),
            (
                "Command Palette".to_string(),
                Message::RunMenuAction(MenuAction::TogglePalette),
            ),
        ],
        TopMenu::Selection => vec![
            (
                "Toggle Split".to_string(),
                Message::RunMenuAction(MenuAction::ToggleSplit),
            ),
            (
                "Focus Primary".to_string(),
                Message::RunMenuAction(MenuAction::FocusPrimary),
            ),
            (
                "Focus Secondary".to_string(),
                Message::RunMenuAction(MenuAction::FocusSecondary),
            ),
            (
                "Widen Primary".to_string(),
                Message::RunMenuAction(MenuAction::WidenPrimary),
            ),
            (
                "Widen Secondary".to_string(),
                Message::RunMenuAction(MenuAction::WidenSecondary),
            ),
        ],
        TopMenu::View => vec![
            (
                "Explorer".to_string(),
                Message::RunMenuAction(MenuAction::ShowExplorer),
            ),
            (
                "Search".to_string(),
                Message::RunMenuAction(MenuAction::ShowSearch),
            ),
            (
                "Source Control".to_string(),
                Message::RunMenuAction(MenuAction::ShowSourceControl),
            ),
            (
                "Toggle Terminal".to_string(),
                Message::RunMenuAction(MenuAction::ToggleTerminal),
            ),
        ],
        TopMenu::Terminal => vec![
            (
                "Run Command".to_string(),
                Message::RunMenuAction(MenuAction::RunTerminalCommand),
            ),
            (
                "Clear".to_string(),
                Message::RunMenuAction(MenuAction::ClearTerminal),
            ),
            (
                "Restart".to_string(),
                Message::RunMenuAction(MenuAction::RestartTerminal),
            ),
        ],
        TopMenu::Help => vec![
            (
                "Connect LSP".to_string(),
                Message::RunMenuAction(MenuAction::ConnectLsp),
            ),
            (
                "Disconnect LSP".to_string(),
                Message::RunMenuAction(MenuAction::DisconnectLsp),
            ),
            (
                "Refresh Diagnostics".to_string(),
                Message::RunMenuAction(MenuAction::RefreshDiagnostics),
            ),
        ],
    };

    for (label, message) in actions {
        items = items.push(
            button(text(label).size(14))
                .width(Length::Fill)
                .on_press(message)
                .style(theme::menu_item_style)
                .padding([7, 10])
                .width(Length::Fill),
        );
    }

    if menu == TopMenu::File {
        let recent_trigger = button(
            row![
                text("Open Recent").size(14),
                text(">").size(14),
            ]
            .spacing(32)
        )
        .on_press(Message::ToggleRecentMenu)
        .style(theme::menu_item_style)
        .padding([7, 10])
        .width(Length::Fill);

        let file_menu = column![items, recent_trigger]
            .spacing(2)
            .width(Length::Shrink);

        if recent_menu_open {
            let mut recent_items = column!().spacing(2).padding(4);
            if recent_workspaces.is_empty() {
                recent_items = recent_items.push(
                    container(text("No recent workspaces").size(12))
                        .padding([5, 10])
                        .width(Length::Fill),
                );
            } else {
                for (index, item) in recent_workspaces.iter().enumerate() {
                    recent_items = recent_items.push(
                    button(text(describe_recent(item)).size(13))
                        .on_press(Message::OpenRecentWorkspace(index))
                        .style(theme::menu_item_style)
                        .padding([7, 10])
                        .width(Length::Fill),
                );
                }
            }

            return row![
                file_menu,
                container(recent_items)
                    .padding([4, 8])
                    .width(Length::Fixed(240.0))
                    .style(theme::menu_dropdown_style),
            ]
            .spacing(4)
            .into();
        }

        return file_menu.into();
    }

    items.into()
}

fn menu_offset(menu: TopMenu) -> f32 {
    match menu {
        TopMenu::File => 8.0,
        TopMenu::Edit => 62.0,
        TopMenu::Selection => 116.0,
        TopMenu::View => 208.0,
        TopMenu::Terminal => 262.0,
        TopMenu::Help => 336.0,
    }
}
