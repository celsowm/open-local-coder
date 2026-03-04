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
}

impl DocumentTab {
    pub fn new_scratch(index: usize) -> Self {
        let title = format!("untitled-{index}.rs");
        let content = text_editor::Content::with_text(
            "fn main() {\n    println!(\"hello from ForgeCode v5.1\");\n}\n",
        );

        let mut tab = Self {
            path: None,
            title,
            content,
            dirty: false,
            analysis: SyntaxReport::default(),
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
        };

        tab.refresh_analysis();
        tab
    }

    pub fn refresh_analysis(&mut self) {
        let source = self.content.text();
        self.analysis = syntax::analyze(self.path.as_deref(), &self.title, &source);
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
