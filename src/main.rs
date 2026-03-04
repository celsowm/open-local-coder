mod app;
mod components;
mod editor;
mod git_panel;
mod highlight;
mod lsp_client;
mod lsp_toolchain;
mod palette;
mod settings;
mod syntax;
mod terminal_pty;
mod theme;
mod workspace;

use app::{subscription, update, view, ForgeCode};
use iced::{window, Font, Size, Theme};

fn main() -> iced::Result {
    iced::application(ForgeCode::default, update, view)
        .theme(Theme::Dark)
        .subscription(subscription)
        .default_font(Font::MONOSPACE)
        .antialiasing(true)
        .window(window::Settings {
            size: Size::new(1600.0, 980.0),
            min_size: Some(Size::new(1200.0, 760.0)),
            ..window::Settings::default()
        })
        .run()
}
