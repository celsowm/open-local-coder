use std::path::Path;

use tree_sitter::{Node, Parser};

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
}

pub fn analyze(path: Option<&Path>, title: &str, source: &str) -> SyntaxReport {
    let is_rust = path
        .and_then(|path| path.extension().and_then(|ext| ext.to_str()))
        .map(|ext| ext.eq_ignore_ascii_case("rs"))
        .unwrap_or_else(|| title.ends_with(".rs"));

    if !is_rust {
        return SyntaxReport {
            language_label: "Plaintext".to_string(),
            symbols: Vec::new(),
            diagnostics: Vec::new(),
            hints: vec![
                "Tree-sitter outline is enabled for Rust files in this prototype.".to_string(),
            ],
            node_count: 0,
            tree_depth: 0,
        };
    }

    let mut parser = Parser::new();

    if parser
        .set_language(&tree_sitter_rust::LANGUAGE.into())
        .is_err()
    {
        return SyntaxReport {
            language_label: "Rust".to_string(),
            symbols: Vec::new(),
            diagnostics: vec!["Failed to load the tree-sitter-rust grammar.".to_string()],
            hints: Vec::new(),
            node_count: 0,
            tree_depth: 0,
        };
    }

    let Some(tree) = parser.parse(source, None) else {
        return SyntaxReport {
            language_label: "Rust".to_string(),
            symbols: Vec::new(),
            diagnostics: vec!["The parser could not produce a syntax tree.".to_string()],
            hints: Vec::new(),
            node_count: 0,
            tree_depth: 0,
        };
    };

    let root = tree.root_node();
    let mut symbols = Vec::new();
    collect_symbols(root, source, 0, &mut symbols);

    let mut diagnostics = Vec::new();
    if root.has_error() {
        diagnostics.push("Tree-sitter detected syntax errors.".to_string());
        collect_error_nodes(root, &mut diagnostics);
        if diagnostics.len() > 8 {
            diagnostics.truncate(8);
        }
    }

    let (node_count, tree_depth) = stats(root);

    SyntaxReport {
        language_label: "Rust".to_string(),
        symbols,
        diagnostics,
        hints: if root.has_error() {
            Vec::new()
        } else {
            vec!["Tree-sitter parsed this file cleanly.".to_string()]
        },
        node_count,
        tree_depth,
    }
}

fn collect_symbols(node: Node<'_>, source: &str, depth: usize, out: &mut Vec<SymbolItem>) {
    let next_depth = if let Some(symbol) = symbol_from_node(node, source, depth) {
        out.push(symbol);
        depth + 1
    } else {
        depth
    };

    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_symbols(child, source, next_depth, out);
    }
}

fn symbol_from_node(node: Node<'_>, source: &str, depth: usize) -> Option<SymbolItem> {
    let line = node.start_position().row + 1;
    let make = |label: String| SymbolItem { label, line, depth };

    match node.kind() {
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
    }
}

fn collect_error_nodes(node: Node<'_>, out: &mut Vec<String>) {
    if node.is_error() {
        let point = node.start_position();
        out.push(format!(
            "Syntax error near line {}, column {}.",
            point.row + 1,
            point.column + 1
        ));
    }

    if out.len() >= 8 {
        return;
    }

    let mut cursor = node.walk();
    for child in node.children(&mut cursor) {
        collect_error_nodes(child, out);
        if out.len() >= 8 {
            return;
        }
    }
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
