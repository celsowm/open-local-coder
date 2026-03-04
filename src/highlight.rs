use std::ops::Range;

use iced::highlighter as iced_hl;
use iced::widget::text::Highlighter as HighlighterTrait;
use iced::{Color, Font};
use iced_core::text::highlighter::Format;

#[derive(Debug, Clone, PartialEq)]
pub struct ErrorHighlighterSettings {
    pub inner: iced_hl::Settings,
    pub errors: Vec<Vec<Range<usize>>>,
}

#[derive(Debug, Clone)]
pub(crate) struct HighlightSnapshot {
    color: Option<Color>,
    font: Option<Font>,
}

pub enum ErrorHighlight {
    Syntax(HighlightSnapshot),
    Error,
}

pub struct ErrorHighlighter {
    inner: iced_hl::Highlighter,
    errors: Vec<Vec<Range<usize>>>,
    current_line: usize,
}

impl HighlighterTrait for ErrorHighlighter {
    type Settings = ErrorHighlighterSettings;
    type Highlight = ErrorHighlight;
    type Iterator<'a> = Box<dyn Iterator<Item = (Range<usize>, ErrorHighlight)> + 'a>;

    fn new(settings: &Self::Settings) -> Self {
        Self {
            inner: HighlighterTrait::new(&settings.inner),
            errors: settings.errors.clone(),
            current_line: 0,
        }
    }

    fn update(&mut self, new_settings: &Self::Settings) {
        self.inner.update(&new_settings.inner);
        self.errors = new_settings.errors.clone();
    }

    fn change_line(&mut self, line: usize) {
        self.inner.change_line(line);
        self.current_line = line;
    }

    fn highlight_line(&mut self, line: &str) -> Self::Iterator<'_> {
        let line_index = self.current_line;
        self.current_line += 1;

        let syntax_spans: Vec<(Range<usize>, HighlightSnapshot)> = self
            .inner
            .highlight_line(line)
            .map(|(range, hl)| {
                let fmt = hl.to_format();
                (
                    range,
                    HighlightSnapshot {
                        color: fmt.color,
                        font: fmt.font,
                    },
                )
            })
            .collect();

        let error_ranges: Vec<Range<usize>> = self
            .errors
            .get(line_index)
            .cloned()
            .unwrap_or_default();

        if error_ranges.is_empty() {
            return Box::new(
                syntax_spans
                    .into_iter()
                    .map(|(r, snap)| (r, ErrorHighlight::Syntax(snap))),
            );
        }

        let merged = merge_spans(syntax_spans, error_ranges);
        Box::new(merged.into_iter())
    }

    fn current_line(&self) -> usize {
        self.inner.current_line()
    }
}

const ERROR_COLOR: Color = Color {
    r: 1.0,
    g: 0.3,
    b: 0.3,
    a: 1.0,
};

pub fn to_format(highlight: &ErrorHighlight, _theme: &iced::Theme) -> Format<Font> {
    match highlight {
        ErrorHighlight::Error => Format {
            color: Some(ERROR_COLOR),
            font: None,
        },
        ErrorHighlight::Syntax(snap) => Format {
            color: snap.color,
            font: snap.font,
        },
    }
}

fn merge_spans(
    syntax: Vec<(Range<usize>, HighlightSnapshot)>,
    errors: Vec<Range<usize>>,
) -> Vec<(Range<usize>, ErrorHighlight)> {
    let mut boundaries = Vec::new();
    for (r, _) in &syntax {
        boundaries.push(r.start);
        boundaries.push(r.end);
    }
    for r in &errors {
        boundaries.push(r.start);
        boundaries.push(r.end);
    }
    boundaries.sort_unstable();
    boundaries.dedup();

    let mut out = Vec::new();

    for window in boundaries.windows(2) {
        let (lo, hi) = (window[0], window[1]);
        if lo >= hi {
            continue;
        }
        let sub = lo..hi;

        let is_error = errors.iter().any(|e| e.start <= lo && hi <= e.end);

        if is_error {
            out.push((sub, ErrorHighlight::Error));
        } else if let Some((_, snap)) =
            syntax.iter().find(|(r, _)| r.start <= lo && hi <= r.end)
        {
            out.push((sub, ErrorHighlight::Syntax(snap.clone())));
        }
    }

    out
}
