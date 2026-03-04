use iced::widget::svg;
use iced::widget::svg::Handle;
use iced::{Color, Length, Theme};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IconName {
    Files,
    Search,
    SourceControl,
    FolderOpen,
    Palette,
    Terminal,
}

pub fn icon(name: IconName, size: f32, color: Color) -> iced::widget::Svg<'static, Theme> {
    iced::widget::Svg::new(Handle::from_memory(svg_source(name).as_bytes().to_vec()))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |_theme, _status| svg::Style { color: Some(color) })
}

fn svg_source(name: IconName) -> &'static str {
    match name {
        IconName::Files => {
            r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" xmlns="http://www.w3.org/2000/svg"><path d="M3 6a2 2 0 0 1 2-2h5l2 2h7a2 2 0 0 1 2 2v10a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2V6z"/><path d="M3 9h18"/></svg>"#
        }
        IconName::Search => {
            r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" xmlns="http://www.w3.org/2000/svg"><circle cx="11" cy="11" r="6"/><path d="m20 20-4.35-4.35"/></svg>"#
        }
        IconName::SourceControl => {
            r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" xmlns="http://www.w3.org/2000/svg"><path d="M7 6a2 2 0 1 0-2 2v8a2 2 0 1 0 2 2"/><path d="M17 6a2 2 0 1 1 2 2v8a2 2 0 1 1-2 2"/><path d="M7 8h10"/><path d="M7 16h10"/></svg>"#
        }
        IconName::FolderOpen => {
            r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" xmlns="http://www.w3.org/2000/svg"><path d="M3 19V7a2 2 0 0 1 2-2h4l2 2h8a2 2 0 0 1 2 2v2"/><path d="M3 19l3-8h15l-3 8H3z"/></svg>"#
        }
        IconName::Palette => {
            r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" xmlns="http://www.w3.org/2000/svg"><path d="M12 3a9 9 0 1 0 0 18h1a3 3 0 0 0 0-6h-1a2 2 0 0 1 0-4 4 4 0 1 0 0-8z"/><path d="M7.5 10h.01"/><path d="M12 7h.01"/><path d="M16.5 10h.01"/></svg>"#
        }
        IconName::Terminal => {
            r#"<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" xmlns="http://www.w3.org/2000/svg"><path d="m4 6 4 4-4 4"/><path d="M12 14h8"/><rect x="3" y="4" width="18" height="16" rx="2"/></svg>"#
        }
    }
}
