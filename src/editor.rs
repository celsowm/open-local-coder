use std::ops::Range;
use std::path::{Path, PathBuf};

use iced::widget::text_editor;

use crate::syntax::{self, SyntaxReport};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditorPane {
    Primary,
    Secondary,
}

impl EditorPane {
    pub fn label(self) -> &'static str {
        match self {
            Self::Primary => "PRIMARY",
            Self::Secondary => "SPLIT",
        }
    }
}

#[derive(Debug, Clone)]
pub struct SearchHit {
    pub line: usize,
    pub column: usize,
    pub preview: String,
}

#[derive(Debug, Clone)]
pub struct DocumentTab {
    pub path: Option<PathBuf>,
    pub title: String,
    pub content: text_editor::Content,
    pub dirty: bool,
    pub analysis: SyntaxReport,
    pub diagnostic_spans: Vec<Vec<Range<usize>>>,
    pub last_edit: Option<std::time::Instant>,
}

impl DocumentTab {
    pub fn new_scratch(index: usize) -> Self {
        let title = format!("untitled-{index}.txt");
        let content = text_editor::Content::with_text("");

        let mut tab = Self {
            path: None,
            title,
            content,
            dirty: false,
            analysis: SyntaxReport::default(),
            diagnostic_spans: Vec::new(),
            last_edit: None,
        };

        tab.refresh_analysis();
        tab
    }

    pub fn from_file(path: PathBuf, source: String) -> Self {
        let title = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("untitled")
            .to_string();

        let content = text_editor::Content::with_text(&source);

        let mut tab = Self {
            path: Some(path),
            title,
            content,
            dirty: false,
            analysis: SyntaxReport::default(),
            diagnostic_spans: Vec::new(),
            last_edit: None,
        };

        tab.refresh_analysis();
        tab
    }

    pub fn refresh_analysis(&mut self) {
        let source = self.content.text();
        self.analysis = syntax::analyze(self.path.as_deref(), &self.title, &source);
    }

    pub fn highlight_token(&self) -> String {
        syntax::highlight_token(self.path.as_deref(), &self.title)
    }

    pub fn refresh_diagnostic_spans(&mut self, workspace_root: &Path, lines: &[String]) {
        let resolved = self.resolved_path(workspace_root);
        let resolved_text = normalize_path(&resolved);
        let text = self.content.text();
        let text_lines: Vec<&str> = text.split('\n').collect();
        let line_count = text_lines.len().max(1);
        let mut spans = vec![Vec::new(); line_count];

        for line in lines {
            let Some((path_text, line_number, column_number)) = parse_short_diagnostic_location(line) else {
                continue;
            };

            if normalize_path(Path::new(path_text)) != resolved_text {
                continue;
            }

            if line_number == 0 || column_number == 0 {
                continue;
            }

            let line_index = line_number - 1;
            if line_index >= spans.len() {
                continue;
            }

            let line_len = text_lines
                .get(line_index)
                .map(|text| text.chars().count())
                .unwrap_or(0);

            if line_len == 0 {
                continue;
            }

            spans[line_index].push(0..line_len);
        }

        self.diagnostic_spans = spans;
    }

    pub fn clear_diagnostic_spans(&mut self) {
        self.diagnostic_spans.clear();
    }

    pub fn resolved_path(&self, workspace_root: &Path) -> PathBuf {
        self.path
            .clone()
            .unwrap_or_else(|| workspace_root.join(&self.title))
    }

    pub fn text(&self) -> String {
        self.content.text()
    }

    pub fn display_title(&self) -> String {
        if self.dirty {
            format!("{}*", self.title)
        } else {
            self.title.clone()
        }
    }

    pub fn cursor_label(&self) -> String {
        let position = self.content.cursor().position;
        format!("Ln {}, Col {}", position.line + 1, position.column + 1)
    }

    pub fn cursor_line_column(&self) -> (usize, usize) {
        let position = self.content.cursor().position;
        (position.line, position.column)
    }

    pub fn search_hits(&self, query: &str) -> Vec<SearchHit> {
        let query = query.trim();
        if query.is_empty() {
            return Vec::new();
        }

        let mut hits = Vec::new();

        for (line_index, line) in self.text().lines().enumerate() {
            let mut offset = 0;

            while let Some(found) = line[offset..].find(query) {
                let column = offset + found;
                let preview = line.trim().to_string();

                hits.push(SearchHit {
                    line: line_index + 1,
                    column: column + 1,
                    preview,
                });

                offset = column + query.len();
                if offset >= line.len() {
                    break;
                }
            }
        }

        hits
    }
}

fn parse_short_diagnostic_location(line: &str) -> Option<(&str, usize, usize)> {
    let bytes = line.as_bytes();

    for first_colon in 0..bytes.len() {
        if bytes[first_colon] != b':' {
            continue;
        }

        let mut second_colon = first_colon + 1;
        while second_colon < bytes.len() && bytes[second_colon].is_ascii_digit() {
            second_colon += 1;
        }

        if second_colon == first_colon + 1
            || second_colon >= bytes.len()
            || bytes[second_colon] != b':'
        {
            continue;
        }

        let mut third_colon = second_colon + 1;
        while third_colon < bytes.len() && bytes[third_colon].is_ascii_digit() {
            third_colon += 1;
        }

        if third_colon == second_colon + 1
            || third_colon >= bytes.len()
            || bytes[third_colon] != b':'
        {
            continue;
        }

        let path = &line[..first_colon];
        let line_number = line[first_colon + 1..second_colon].parse().ok()?;
        let column_number = line[second_colon + 1..third_colon].parse().ok()?;
        return Some((path, line_number, column_number));
    }

    None
}

fn normalize_path(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/").to_ascii_lowercase()
}

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    use super::{parse_short_diagnostic_location, DocumentTab};

    #[test]
    fn parses_windows_short_diagnostic_locations() {
        let line = r"C:\repo\src\main.rs:12:7: error: expected `,`";
        let parsed = parse_short_diagnostic_location(line);

        assert_eq!(parsed, Some((r"C:\repo\src\main.rs", 12, 7)));
    }

    #[test]
    fn diagnostic_spans_cover_the_full_line() {
        let path = PathBuf::from(r"C:\repo\src\main.rs");
        let mut tab = DocumentTab::from_file(
            path.clone(),
            "fn main() {\n    let x = 1\n}\n".to_string(),
        );

        tab.refresh_diagnostic_spans(
            Path::new(r"C:\repo"),
            &[format!(
                "{}:2:9: error: expected `;`",
                path.display()
            )],
        );

        assert_eq!(tab.diagnostic_spans[1], vec![0..13]);
    }
}
