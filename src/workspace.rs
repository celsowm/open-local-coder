use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone)]
pub struct FileEntry {
    pub path: PathBuf,
    pub name: String,
    pub depth: usize,
    pub is_dir: bool,
}

pub fn default_root() -> PathBuf {
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

pub fn scan_workspace(root: &Path, max_depth: usize, max_items: usize) -> Vec<FileEntry> {
    let mut entries = Vec::new();
    let mut seen = 0;
    visit_dir(root, 0, max_depth, max_items, &mut seen, &mut entries);
    entries
}

fn visit_dir(
    dir: &Path,
    depth: usize,
    max_depth: usize,
    max_items: usize,
    seen: &mut usize,
    entries: &mut Vec<FileEntry>,
) {
    if depth > max_depth || *seen >= max_items {
        return;
    }

    let read_dir = match fs::read_dir(dir) {
        Ok(read_dir) => read_dir,
        Err(_) => return,
    };

    let mut paths: Vec<PathBuf> = read_dir
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| {
            let Some(name) = path.file_name().and_then(|name| name.to_str()) else {
                return false;
            };

            !name.starts_with('.') && name != "target" && name != "node_modules" && name != ".git"
        })
        .collect();

    paths.sort_by_key(|path| {
        let dir_rank = if path.is_dir() { 0 } else { 1 };
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default()
            .to_ascii_lowercase();
        (dir_rank, name)
    });

    for path in paths {
        if *seen >= max_items {
            break;
        }

        let is_dir = path.is_dir();
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("?")
            .to_string();

        entries.push(FileEntry {
            path: path.clone(),
            name,
            depth,
            is_dir,
        });

        *seen += 1;

        if is_dir {
            visit_dir(&path, depth + 1, max_depth, max_items, seen, entries);
        }
    }
}

pub fn filter_entries<'a>(entries: &'a [FileEntry], query: &str) -> Vec<&'a FileEntry> {
    let query = query.trim().to_ascii_lowercase();

    if query.is_empty() {
        return entries.iter().collect();
    }

    entries
        .iter()
        .filter(|entry| {
            entry.name.to_ascii_lowercase().contains(&query)
                || entry
                    .path
                    .to_string_lossy()
                    .to_ascii_lowercase()
                    .contains(&query)
        })
        .collect()
}

pub fn cargo_check_lines(root: &Path, max_lines: usize) -> Vec<String> {
    let output = Command::new("cargo")
        .args(["check", "--message-format", "short", "--quiet"])
        .current_dir(root)
        .output();

    let Ok(output) = output else {
        return vec!["cargo was not available or cargo check could not be started.".to_string()];
    };

    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);

    let mut lines = Vec::new();
    for line in stdout.lines().chain(stderr.lines()) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        lines.push(trimmed.to_string());
        if lines.len() >= max_lines {
            break;
        }
    }

    if lines.is_empty() {
        lines.push("cargo check finished without surfaced diagnostics.".to_string());
    }

    lines
}
