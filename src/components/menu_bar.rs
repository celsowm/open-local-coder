use iced::widget::{button, text};
use iced::{Element, Length};

use iced_aw::menu::Menu;
use iced_aw::{menu_bar, menu_items};

use crate::app::{MenuAction, Message, TopMenu};

pub fn view(
    _open_menu: Option<TopMenu>,
    _recent_menu_open: bool,
    _recent_workspaces: &[crate::workspace::RecentWorkspace],
) -> Element<'static, Message> {
    let menu = menu_bar!(
        (
            text("File"),
            Menu::new(menu_items!(
                (menu_action_button("New File", MenuAction::NewFile)),
                (menu_action_button("Save", MenuAction::Save)),
                (menu_action_button("Open Folder...", MenuAction::OpenFolder)),
                (menu_action_button(
                    "Open Workspace from File...",
                    MenuAction::OpenWorkspaceFile
                )),
                (menu_action_button("Reload Workspace", MenuAction::ReloadWorkspace))
            ))
            .width(240.0)
        ),
        (
            text("Edit"),
            Menu::new(menu_items!(
                (menu_action_button("Find in File", MenuAction::ToggleEditorFind)),
                (menu_action_button("Find Next", MenuAction::FindNext)),
                (menu_action_button("Find Previous", MenuAction::FindPrevious)),
                (menu_action_button("Command Palette", MenuAction::TogglePalette))
            ))
            .width(220.0)
        ),
        (
            text("Selection"),
            Menu::new(menu_items!(
                (menu_action_button("Toggle Split", MenuAction::ToggleSplit)),
                (menu_action_button("Focus Primary", MenuAction::FocusPrimary)),
                (menu_action_button("Focus Secondary", MenuAction::FocusSecondary)),
                (menu_action_button("Widen Primary", MenuAction::WidenPrimary)),
                (menu_action_button("Widen Secondary", MenuAction::WidenSecondary))
            ))
            .width(220.0)
        ),
        (
            text("View"),
            Menu::new(menu_items!(
                (menu_action_button("Explorer", MenuAction::ShowExplorer)),
                (menu_action_button("Search", MenuAction::ShowSearch)),
                (menu_action_button("Source Control", MenuAction::ShowSourceControl)),
                (menu_action_button("Toggle Terminal", MenuAction::ToggleTerminal))
            ))
            .width(220.0)
        ),
        (
            text("Terminal"),
            Menu::new(menu_items!(
                (menu_action_button("Run Command", MenuAction::RunTerminalCommand)),
                (menu_action_button("Clear", MenuAction::ClearTerminal)),
                (menu_action_button("Restart", MenuAction::RestartTerminal))
            ))
            .width(220.0)
        ),
        (
            text("Help"),
            Menu::new(menu_items!(
                (menu_action_button("Connect LSP", MenuAction::ConnectLsp)),
                (menu_action_button("Disconnect LSP", MenuAction::DisconnectLsp)),
                (menu_action_button("Refresh Diagnostics", MenuAction::RefreshDiagnostics))
            ))
            .width(230.0)
        )
    )
    .padding(6.0)
    .spacing(4.0);

    iced::widget::container(menu)
        .width(Length::Fill)
        .into()
}

fn menu_action_button(
    label: &'static str,
    action: MenuAction,
) -> iced::widget::Button<'static, Message> {
    button(text(label))
        .width(Length::Fill)
        .on_press(Message::RunMenuAction(action))
}
