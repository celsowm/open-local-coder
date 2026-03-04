use std::ops::Range;
use std::path::Path;

use tree_sitter::{Language, Node, Parser, Tree};

#[allow(dead_code)]
#[derive(Debug, Clone, Default)]
pub struct SymbolItem {
    pub label: String,
    pub line: usize,
    pub depth: usize,
}

#[allow(dead_code)]
#[derive(Debug, Clone, Default)]
pub struct SyntaxReport {
    pub language_label: String,
    pub symbols: Vec<SymbolItem>,
    pub diagnostics: Vec<String>,
    pub hints: Vec<String>,
    pub node_count: usize,
    pub tree_depth: usize,
    pub error_spans: Vec<Vec<Range<usize>>>,
}

#[allow(dead_code)]
pub struct IncrementalParser {
    parser: Parser,
    last_tree: Option<Tree>,
    language: Option<SupportedLanguage>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum SupportedLanguage {
    Rust,
    JavaScript,
    TypeScript,
    Tsx,
    Python,
    Json,
}

#[allow(dead_code)]
impl IncrementalParser {
    pub fn new() -> Self {
        Self {
            parser: Parser::new(),
            last_tree: None,
            language: None,
        }
    }

    pub fn parse(&mut self, path: Option<&Path>, title: &str, source: &str) -> SyntaxReport {
        let Some(language) = detect_language(path, title) else {
            self.invalidate();
            return plaintext_report();
        };

        if self.language != Some(language) {
            if self.parser.set_language(&language.grammar()).is_err() {
                self.invalidate();
                return grammar_load_error(language);
            }

            self.language = Some(language);
            self.last_tree = None;
        }

        let Some(tree) = self.parser.parse(source, self.last_tree.as_ref()) else {
            return parse_failure(language);
        };

        let report = build_report(language, source, &tree);
        self.last_tree = Some(tree);
        report
    }

    pub fn invalidate(&mut self) {
        self.last_tree = None;
        self.language = None;
    }
}

pub fn analyze(path: Option<&Path>, title: &str, source: &str) -> SyntaxReport {
    let Some(language) = detect_language(path, title) else {
        return plaintext_report();
    };

    let mut parser = Parser::new();

    if parser.set_language(&language.grammar()).is_err() {
        return grammar_load_error(language);
    }

    let Some(tree) = parser.parse(source, None) else {
        return parse_failure(language);
    };

    build_report(language, source, &tree)
}

pub fn highlight_token(path: Option<&Path>, title: &str) -> String {
    path.and_then(|path| path.extension().and_then(|ext| ext.to_str()))
        .or_else(|| Path::new(title).extension().and_then(|ext| ext.to_str()))
        .map(|ext| ext.to_ascii_lowercase())
        .unwrap_or_else(|| "txt".to_string())
}

fn detect_language(path: Option<&Path>, title: &str) -> Option<SupportedLanguage> {
    let extension = path
        .and_then(|path| path.extension().and_then(|ext| ext.to_str()))
        .or_else(|| Path::new(title).extension().and_then(|ext| ext.to_str()))?
        .to_ascii_lowercase();

    match extension.as_str() {
        "rs" => Some(SupportedLanguage::Rust),
        "js" | "mjs" | "cjs" | "jsx" => Some(SupportedLanguage::JavaScript),
        "ts" | "mts" | "cts" => Some(SupportedLanguage::TypeScript),
        "tsx" => Some(SupportedLanguage::Tsx),
        "py" => Some(SupportedLanguage::Python),
        "json" => Some(SupportedLanguage::Json),
        _ => None,
    }
}

fn plaintext_report() -> SyntaxReport {
    SyntaxReport {
        language_label: "Plaintext".to_string(),
        symbols: Vec::new(),
        diagnostics: Vec::new(),
        hints: vec![
            "Local syntax diagnostics are enabled for Rust, JavaScript, TypeScript, TSX, Python, and JSON.".to_string(),
        ],
        node_count: 0,
        tree_depth: 0,
        error_spans: Vec::new(),
    }
}

fn grammar_load_error(language: SupportedLanguage) -> SyntaxReport {
    SyntaxReport {
        language_label: language.label().to_string(),
        symbols: Vec::new(),
        diagnostics: vec![format!(
            "Failed to load the {} grammar.",
            language.label()
        )],
        hints: Vec::new(),
        node_count: 0,
        tree_depth: 0,
        error_spans: Vec::new(),
    }
}

fn parse_failure(language: SupportedLanguage) -> SyntaxReport {
    SyntaxReport {
        language_label: language.label().to_string(),
        symbols: Vec::new(),
        diagnostics: vec!["The parser could not produce a syntax tree.".to_string()],
        hints: Vec::new(),
        node_count: 0,
        tree_depth: 0,
        error_spans: Vec::new(),
    }
}

fn build_report(language: SupportedLanguage, source: &str, tree: &Tree) -> SyntaxReport {
    let root = tree.root_node();
    let mut symbols = Vec::new();
    collect_symbols(language, root, source, 0, &mut symbols);

    let mut diagnostics = Vec::new();
    let has_syntax_issues = tree_has_syntax_issues(tree);
    let error_spans = if has_syntax_issues {
        diagnostics.push(format!("{} syntax errors detected.", language.label()));
        collect_error_nodes(root, &mut diagnostics, false);
        if diagnostics.len() > 8 {
            diagnostics.truncate(8);
        }
        collect_error_spans(source, tree)
    } else {
        Vec::new()
    };

    let (node_count, tree_depth) = stats(root);

    SyntaxReport {
        language_label: language.label().to_string(),
        symbols,
        diagnostics,
        hints: if has_syntax_issues {
            Vec::new()
        } else {
            vec![format!("{} parsed cleanly.", language.label())]
        },
        node_count,
        tree_depth,
        error_spans,
    }
}

impl SupportedLanguage {
    fn label(self) -> &'static str {
        match self {
            Self::Rust => "Rust",
            Self::JavaScript => "JavaScript",
            Self::TypeScript => "TypeScript",
            Self::Tsx => "TSX",
            Self::Python => "Python",
            Self::Json => "JSON",
        }
    }

    fn grammar(self) -> Language {
        match self {
            Self::Rust => tree_sitter_rust::LANGUAGE.into(),
            Self::JavaScript => tree_sitter_javascript::LANGUAGE.into(),
            Self::TypeScript => tree_sitter_typescript::LANGUAGE_TYPESCRIPT.into(),
            Self::Tsx => tree_sitter_typescript::LANGUAGE_TSX.into(),
            Self::Python => tree_sitter_python::LANGUAGE.into(),
            Self::Json => tree_sitter_json::LANGUAGE.into(),
        }
    }
}

fn collect_symbols(
    language: SupportedLanguage,
    node: Node<'_>,
    source: &str,
    depth: usize,
    out: &mut Vec<SymbolItem>,
) {
    let next_depth = if let Some(symbol) = symbol_from_node(language, node, source, depth) {
        out.push(symbol);
        depth + 1
    } else {
        depth
    };

    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_symbols(language, child, source, next_depth, out);
    }
}

fn symbol_from_node(
    language: SupportedLanguage,
    node: Node<'_>,
    source: &str,
    depth: usize,
) -> Option<SymbolItem> {
    let line = node.start_position().row + 1;
    let make = |label: String| SymbolItem { label, line, depth };

    match language {
        SupportedLanguage::Rust => match node.kind() {
            "function_item" => Some(make(format!(
                "fn {}",
                snippet(node.child_by_field_name("name")?, source)
            ))),
            "struct_item" => Some(make(format!(
                "struct {}",
                snippet(node.child_by_field_name("name")?, source)
            ))),
            "enum_item" => Some(make(format!(
                "enum {}",
                snippet(node.child_by_field_name("name")?, source)
            ))),
            "trait_item" => Some(make(format!(
                "trait {}",
                snippet(node.child_by_field_name("name")?, source)
            ))),
            "impl_item" => {
                let target = node
                    .child_by_field_name("type")
                    .map(|n| snippet(n, source))
                    .unwrap_or_else(|| "?".to_string());

                let label = if let Some(trait_name) = node.child_by_field_name("trait") {
                    format!("impl {} for {}", snippet(trait_name, source), target)
                } else {
                    format!("impl {}", target)
                };

                Some(make(label))
            }
            "mod_item" => Some(make(format!(
                "mod {}",
                snippet(node.child_by_field_name("name")?, source)
            ))),
            "const_item" => Some(make(format!(
                "const {}",
                snippet(node.child_by_field_name("name")?, source)
            ))),
            "static_item" => Some(make(format!(
                "static {}",
                snippet(node.child_by_field_name("name")?, source)
            ))),
            "macro_definition" => Some(make(format!(
                "macro {}",
                snippet(node.child_by_field_name("name")?, source)
            ))),
            _ => None,
        },
        SupportedLanguage::JavaScript | SupportedLanguage::TypeScript | SupportedLanguage::Tsx => {
            match node.kind() {
                "function_declaration" => Some(make(format!(
                    "function {}",
                    snippet(node.child_by_field_name("name")?, source)
                ))),
                "class_declaration" => Some(make(format!(
                    "class {}",
                    snippet(node.child_by_field_name("name")?, source)
                ))),
                "method_definition" => Some(make(format!(
                    "method {}",
                    snippet(node.child_by_field_name("name")?, source)
                ))),
                "interface_declaration" => Some(make(format!(
                    "interface {}",
                    snippet(node.child_by_field_name("name")?, source)
                ))),
                "type_alias_declaration" => Some(make(format!(
                    "type {}",
                    snippet(node.child_by_field_name("name")?, source)
                ))),
                "enum_declaration" => Some(make(format!(
                    "enum {}",
                    snippet(node.child_by_field_name("name")?, source)
                ))),
                _ => None,
            }
        }
        SupportedLanguage::Python => match node.kind() {
            "function_definition" => Some(make(format!(
                "def {}",
                snippet(node.child_by_field_name("name")?, source)
            ))),
            "class_definition" => Some(make(format!(
                "class {}",
                snippet(node.child_by_field_name("name")?, source)
            ))),
            _ => None,
        },
        SupportedLanguage::Json => None,
    }
}

fn collect_error_nodes(node: Node<'_>, out: &mut Vec<String>, under_error: bool) {
    if node.is_error() {
        let point = node.start_position();
        out.push(format!(
            "Syntax error near line {}, column {}.",
            point.row + 1,
            point.column + 1
        ));
    } else if node.is_missing() && !under_error {
        let point = node.start_position();
        out.push(format!(
            "Missing {} near line {}, column {}.",
            node.kind(),
            point.row + 1,
            point.column + 1
        ));
    }

    if out.len() >= 8 {
        return;
    }

    let child_under_error = under_error || node.is_error();
    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_error_nodes(child, out, child_under_error);
        if out.len() >= 8 {
            return;
        }
    }
}

fn tree_has_syntax_issues(tree: &Tree) -> bool {
    fn walk(node: Node<'_>) -> bool {
        if node.is_error() || node.is_missing() {
            return true;
        }

        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if walk(child) {
                return true;
            }
        }

        false
    }

    walk(tree.root_node())
}

fn stats(root: Node<'_>) -> (usize, usize) {
    fn walk(node: Node<'_>, current_depth: usize, count: &mut usize, max_depth: &mut usize) {
        *count += 1;
        *max_depth = (*max_depth).max(current_depth);

        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            walk(child, current_depth + 1, count, max_depth);
        }
    }

    let mut count = 0;
    let mut max_depth = 0;
    walk(root, 1, &mut count, &mut max_depth);
    (count, max_depth)
}

fn snippet(node: Node<'_>, source: &str) -> String {
    source
        .get(node.byte_range())
        .unwrap_or("")
        .replace('\n', " ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

pub fn collect_error_spans(source: &str, tree: &Tree) -> Vec<Vec<Range<usize>>> {
    let line_offsets: Vec<usize> = std::iter::once(0)
        .chain(source.match_indices('\n').map(|(i, _)| i + 1))
        .collect();

    let total_lines = line_offsets.len();
    let mut per_line: Vec<Vec<Range<usize>>> = vec![vec![]; total_lines];

    let mut cursor = tree.walk();
    traverse_errors(&mut cursor, source, &line_offsets, &mut per_line);
    per_line
}

fn traverse_errors(
    cursor: &mut tree_sitter::TreeCursor,
    source: &str,
    line_offsets: &[usize],
    per_line: &mut [Vec<Range<usize>>],
) {
    let node = cursor.node();
    if node.is_error() || node.is_missing() {
        let start_byte = node.start_byte();
        let start_line = node.start_position().row;
        let end_line = node.end_position().row.min(per_line.len().saturating_sub(1));

        for line in start_line..=end_line {
            if line >= per_line.len() {
                break;
            }

            let line_start = line_offsets[line];
            let line_end = line_offsets
                .get(line + 1)
                .copied()
                .unwrap_or(source.len());

            let mut lo = if line == start_line {
                start_byte.saturating_sub(line_start)
            } else {
                0
            };
            let mut hi = if line == end_line {
                node.end_byte().saturating_sub(line_start)
            } else {
                line_end.saturating_sub(line_start)
            };

            if lo >= hi {
                let line_len = line_end.saturating_sub(line_start);
                if line_len == 0 {
                    continue;
                }

                lo = lo.min(line_len.saturating_sub(1));
                hi = (lo + 1).min(line_len);
            }

            if lo < hi {
                per_line[line].push(lo..hi);
            }
        }

        return;
    }

    if cursor.goto_first_child() {
        loop {
            traverse_errors(cursor, source, line_offsets, per_line);
            if !cursor.goto_next_sibling() {
                break;
            }
        }
        cursor.goto_parent();
    }
}

#[cfg(test)]
mod tests {
    use super::{analyze, highlight_token};

    #[test]
    fn javascript_title_without_path_still_enables_parser_diagnostics() {
        let report = analyze(None, "scratch.js", "function demo( {\n  return 1;\n}\n");

        assert_eq!(report.language_label, "JavaScript");
        assert!(!report.diagnostics.is_empty());
        assert!(report.node_count > 0);
    }

    #[test]
    fn typescript_title_without_path_parses_cleanly() {
        let report = analyze(
            None,
            "scratch.ts",
            "function demo(value: number): number {\n  return value + 1;\n}\n",
        );

        assert_eq!(report.language_label, "TypeScript");
        assert!(report.diagnostics.is_empty());
        assert!(report.node_count > 0);
    }

    #[test]
    fn highlight_token_falls_back_to_title_extension() {
        assert_eq!(highlight_token(None, "scratch.py"), "py");
    }
}
