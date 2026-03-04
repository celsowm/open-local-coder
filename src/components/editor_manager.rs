use crate::app::Message;
use crate::editor::{DocumentTab, EditorPane};
use crate::highlight::{self, ErrorHighlighter, ErrorHighlighterSettings};
use crate::theme;
use iced::widget::{button, container, row, scrollable, text, text_editor, Row};
use iced::{Element, Length};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SearchDirection {
    Forward,
    Backward,
}

pub struct EditorManager {
    pub tabs: Vec<DocumentTab>,
    pub primary_tab: Option<usize>,
    pub secondary_tab: Option<usize>,
    pub focused_pane: EditorPane,
    pub split_open: bool,
    pub primary_weight: u16,
    pub secondary_weight: u16,
    pub find_query: String,
    pub find_index: usize,
    pub next_scratch: usize,
}

impl EditorManager {
    pub fn new() -> Self {
        Self {
            tabs: Vec::new(),
            primary_tab: None,
            secondary_tab: None,
            focused_pane: EditorPane::Primary,
            split_open: false,
            primary_weight: 6,
            secondary_weight: 4,
            find_query: String::new(),
            find_index: 0,
            next_scratch: 1,
        }
    }

    pub fn tab_index_for_pane(&self, pane: EditorPane) -> Option<usize> {
        match pane {
            EditorPane::Primary => self.primary_tab,
            EditorPane::Secondary => self.secondary_tab,
        }
    }

    pub fn focused_tab_index(&self) -> Option<usize> {
        self.tab_index_for_pane(self.focused_pane)
    }

    pub fn focused_tab(&self) -> Option<&DocumentTab> {
        self.focused_tab_index().and_then(|idx| self.tabs.get(idx))
    }

    pub fn view(&self, editor_find_visible: bool) -> Element<'_, Message> {
        let tabs = self.tabs_bar(editor_find_visible);
        let editors = if self.split_open {
            row![
                container(self.editor_pane(EditorPane::Primary))
                    .width(Length::FillPortion(self.primary_weight))
                    .height(Length::Fill),
                container(self.editor_pane(EditorPane::Secondary))
                    .width(Length::FillPortion(self.secondary_weight))
                    .height(Length::Fill),
            ]
            .spacing(1)
            .height(Length::Fill)
        } else {
            row![container(self.editor_pane(EditorPane::Primary))
                .width(Length::Fill)
                .height(Length::Fill)]
            .height(Length::Fill)
        };

        iced::widget::column![tabs, editors]
            .spacing(0)
            .width(Length::FillPortion(6))
            .height(Length::Fill)
            .into()
    }

    fn tabs_bar(&self, editor_find_visible: bool) -> Element<'_, Message> {
        let mut tabs_row = Row::new().spacing(0);

        for (index, tab) in self.tabs.iter().enumerate() {
            let is_primary_active = Some(index) == self.primary_tab;
            let is_secondary_active = self.split_open && Some(index) == self.secondary_tab;
            let is_active = is_primary_active || is_secondary_active;
            let tab_style = if is_active {
                theme::active_tab_style
            } else {
                theme::inactive_tab_style
            };

            let marker = if is_primary_active {
                "● "
            } else if is_secondary_active {
                "◐ "
            } else {
                ""
            };
            let dirty_mark = if tab.dirty { " ●" } else { "" };

            tabs_row = tabs_row.push(
                row![
                    button(
                        text(format!("{}{}{}", marker, tab.display_title(), dirty_mark)).size(13)
                    )
                    .on_press(Message::ActivateTab(index))
                    .style(tab_style)
                    .padding([8, 12]),
                    button(text("✕").size(11))
                        .on_press(Message::CloseTab(index))
                        .style(theme::tab_close_style)
                        .padding([8, 8]),
                ]
                .spacing(0),
            );
        }

        if self.tabs.is_empty() {
            tabs_row = tabs_row.push(text("  NO OPEN TABS").size(11));
        }

        let tabs = container(
            scrollable(tabs_row).direction(iced::widget::scrollable::Direction::Horizontal(
                iced::widget::scrollable::Scrollbar::new()
                    .width(2)
                    .scroller_width(2),
            )),
        )
        .padding([4, 2])
        .width(Length::Fill)
        .style(theme::tab_bar_style);

        if !editor_find_visible {
            return tabs.into();
        }

        let find_row = container(
            row![
                text("Find").size(12),
                iced::widget::text_input("Find in file...", &self.find_query)
                    .on_input(Message::FindQueryChanged)
                    .padding([5, 8])
                    .style(theme::text_input_style)
                    .width(Length::Fill),
                button("Prev")
                    .on_press(Message::FindPrevious)
                    .style(theme::toolbar_button_style)
                    .padding([4, 8]),
                button("Next")
                    .on_press(Message::FindNext)
                    .style(theme::toolbar_button_style)
                    .padding([4, 8]),
                button("Close")
                    .on_press(Message::ToggleEditorFind)
                    .style(theme::toolbar_button_style)
                    .padding([4, 8]),
            ]
            .spacing(6)
            .align_y(iced::Alignment::Center),
        )
        .padding([8, 10])
        .style(theme::panel_header_style)
        .width(Length::Fill);

        iced::widget::column![find_row, tabs].spacing(0).into()
    }

    fn editor_pane(&self, pane: EditorPane) -> Element<'_, Message> {
        let is_focused = self.focused_pane == pane;
        let focus_dot = if is_focused { "▶ " } else { "  " };
        let pane_style = if is_focused {
            theme::editor_focused_style as fn(&iced::Theme) -> iced::widget::container::Style
        } else {
            theme::editor_style
        };

        let header = container(
            row![
                text(format!("{}ACTIVE PANE · {}", focus_dot, pane.label())).size(12),
                button("Set Focus")
                    .on_press(Message::FocusPane(pane))
                    .style(theme::toolbar_button_style)
                    .padding([4, 10]),
            ]
            .spacing(8),
        )
        .padding([6, 10])
        .style(theme::panel_header_style)
        .width(Length::Fill);

        let body: Element<'_, Message> = if let Some(index) = self.tab_index_for_pane(pane) {
            let tab = &self.tabs[index];

            scrollable(
                text_editor(&tab.content)
                    .on_action(move |action| Message::EditorAction(pane, action))
                    .padding(14)
                    .size(15)
                    .height(Length::Shrink)
                    .wrapping(iced::widget::text::Wrapping::None)
                    .highlight_with::<ErrorHighlighter>(
                        ErrorHighlighterSettings {
                            inner: iced::highlighter::Settings {
                                theme: iced::highlighter::Theme::Base16Ocean,
                                token: tab.highlight_token(),
                            },
                            errors: merged_error_spans(
                                &tab.analysis.error_spans,
                                &tab.diagnostic_spans,
                            ),
                        },
                        highlight::to_format,
                    ),
            )
            .direction(iced::widget::scrollable::Direction::Both {
                vertical: iced::widget::scrollable::Scrollbar::new()
                    .width(10)
                    .scroller_width(10)
                    .spacing(2),
                horizontal: iced::widget::scrollable::Scrollbar::new()
                    .width(10)
                    .scroller_width(10)
                    .spacing(2),
            })
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
        } else {
            container(
                iced::widget::column![
                    text("No file open").size(22),
                    text("Open a file from the Explorer, or create a new tab.").size(14),
                ]
                .spacing(10),
            )
            .center_x(iced::Length::Fill)
            .center_y(iced::Length::Fill)
            .height(Length::Fill)
            .into()
        };

        container(iced::widget::column![header, body].spacing(0))
            .height(Length::Fill)
            .style(pane_style)
            .into()
    }
    pub fn move_search(&mut self, direction: SearchDirection) -> String {
        let Some(tab) = self.focused_tab() else {
            return "Open a file before searching.".into();
        };

        let hits = tab.search_hits(&self.find_query);

        if hits.is_empty() {
            self.find_index = 0;
            return "No matches in the focused buffer.".into();
        }

        match direction {
            SearchDirection::Forward => {
                self.find_index = (self.find_index + 1) % hits.len();
            }
            SearchDirection::Backward => {
                self.find_index = if self.find_index == 0 {
                    hits.len() - 1
                } else {
                    self.find_index - 1
                };
            }
        }

        let hit = &hits[self.find_index];
        format!(
            "Match {}/{} at L{}:C{} — {}",
            self.find_index + 1,
            hits.len(),
            hit.line,
            hit.column,
            hit.preview
        )
    }

    pub fn update_search_status(&mut self) -> Option<String> {
        if self.find_query.trim().is_empty() {
            return None;
        }

        let Some(tab) = self.focused_tab() else {
            return None;
        };

        let hits = tab.search_hits(&self.find_query);
        if hits.is_empty() {
            Some("No matches in the focused buffer.".into())
        } else {
            self.find_index = self.find_index.min(hits.len().saturating_sub(1));
            let hit = &hits[self.find_index];
            Some(format!(
                "{} match(es). Current match at L{}:C{}.",
                hits.len(),
                hit.line,
                hit.column
            ))
        }
    }

    pub fn find_status_text(&self) -> String {
        if self.find_query.trim().is_empty() {
            return "search: idle".to_string();
        }

        let Some(tab) = self.focused_tab() else {
            return "search: no file".to_string();
        };

        let hits = tab.search_hits(&self.find_query);
        if hits.is_empty() {
            "search: 0 matches".to_string()
        } else {
            format!("search: {} matches", hits.len())
        }
    }

    pub fn active_status_label(&self, repo_found: bool, branch_name: &str) -> String {
        match self.focused_tab() {
            Some(tab) => format!(
                "{} · {} · split {}:{} · git {}",
                tab.display_title(),
                tab.cursor_label(),
                self.primary_weight,
                self.secondary_weight,
                if repo_found { branch_name } else { "offline" }
            ),
            None => format!(
                "No file · split {}:{} · git {}",
                self.primary_weight,
                self.secondary_weight,
                if repo_found { branch_name } else { "offline" }
            ),
        }
    }
}

fn merged_error_spans(
    syntax_spans: &[Vec<std::ops::Range<usize>>],
    diagnostic_spans: &[Vec<std::ops::Range<usize>>],
) -> Vec<Vec<std::ops::Range<usize>>> {
    let line_count = syntax_spans.len().max(diagnostic_spans.len());
    let mut merged = Vec::with_capacity(line_count);

    for line_index in 0..line_count {
        let mut line = Vec::new();

        if let Some(spans) = syntax_spans.get(line_index) {
            line.extend(spans.iter().cloned());
        }

        if let Some(spans) = diagnostic_spans.get(line_index) {
            line.extend(spans.iter().cloned());
        }

        merged.push(line);
    }

    merged
}
