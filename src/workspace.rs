use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone)]
pub struct FileEntry {
    pub path: PathBuf,
    pub name: String,
    pub depth: usize,
    pub is_dir: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum WorkspaceKind {
    Folder,
    WorkspaceFile,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceFolder {
    pub name: String,
    pub path: PathBuf,
}

#[derive(Debug, Clone)]
pub struct WorkspaceState {
    pub kind: WorkspaceKind,
    pub display_name: String,
    pub source_path: Option<PathBuf>,
    pub folders: Vec<WorkspaceFolder>,
    pub primary_root: PathBuf,
}

#[derive(Debug, Clone)]
pub struct WorkspaceTree {
    pub folder: WorkspaceFolder,
    pub entries: Vec<FileEntry>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RecentWorkspace {
    pub kind: WorkspaceKind,
    pub label: String,
    pub path: PathBuf,
    pub last_opened: u64,
}

#[derive(Debug, Clone)]
pub struct SearchResult {
    pub root_name: String,
    pub path: PathBuf,
    pub file_name: String,
    pub relative_path: String,
}

#[derive(Debug, Deserialize)]
struct WorkspaceFileDoc {
    #[serde(default)]
    folders: Vec<WorkspaceFolderDoc>,
}

#[derive(Debug, Deserialize)]
struct WorkspaceFolderDoc {
    path: String,
    #[serde(default)]
    name: Option<String>,
}

pub fn default_root() -> PathBuf {
    std::env::current_dir().unwrap_or_else(|_| PathBuf::from("."))
}

pub fn default_state() -> WorkspaceState {
    folder_state(default_root())
}

pub fn folder_state(path: PathBuf) -> WorkspaceState {
    let name = path
        .file_name()
        .and_then(|part| part.to_str())
        .filter(|part| !part.is_empty())
        .map(|part| part.to_string())
        .unwrap_or_else(|| path.to_string_lossy().into_owned());

    WorkspaceState {
        kind: WorkspaceKind::Folder,
        display_name: name.clone(),
        source_path: Some(path.clone()),
        folders: vec![WorkspaceFolder {
            name,
            path: path.clone(),
        }],
        primary_root: path,
    }
}

pub fn load_workspace_file(path: &Path) -> Result<(WorkspaceState, Vec<String>), String> {
    let source = fs::read_to_string(path)
        .map_err(|error| format!("Failed to read {}: {error}", path.display()))?;
    let parsed: WorkspaceFileDoc = serde_json::from_str(&source)
        .map_err(|error| format!("Failed to parse {}: {error}", path.display()))?;

    let base_dir = path.parent().unwrap_or_else(|| Path::new("."));
    let mut warnings = Vec::new();
    let mut folders = Vec::new();

    for item in parsed.folders {
        let candidate = PathBuf::from(&item.path);
        let resolved = if candidate.is_absolute() {
            candidate
        } else {
            base_dir.join(candidate)
        };

        if !resolved.is_dir() {
            warnings.push(format!("Skipped missing folder {}", resolved.display()));
            continue;
        }

        let name = item
            .name
            .filter(|value| !value.trim().is_empty())
            .unwrap_or_else(|| {
                resolved
                    .file_name()
                    .and_then(|part| part.to_str())
                    .unwrap_or("workspace")
                    .to_string()
            });

        folders.push(WorkspaceFolder {
            name,
            path: resolved,
        });
    }

    if folders.is_empty() {
        return Err(format!("No valid folders were found in {}", path.display()));
    }

    let display_name = path
        .file_stem()
        .and_then(|part| part.to_str())
        .unwrap_or("workspace")
        .to_string();

    let primary_root = folders[0].path.clone();

    Ok((
        WorkspaceState {
            kind: WorkspaceKind::WorkspaceFile,
            display_name,
            source_path: Some(path.to_path_buf()),
            folders,
            primary_root,
        },
        warnings,
    ))
}

pub fn scan_workspace(root: &Path, max_depth: usize, max_items: usize) -> Vec<FileEntry> {
    let mut entries = Vec::new();
    let mut seen = 0;
    visit_dir(root, 0, max_depth, max_items, &mut seen, &mut entries);
    entries
}

pub fn scan_workspace_folders(
    folders: &[WorkspaceFolder],
    max_depth: usize,
    max_items: usize,
) -> Vec<WorkspaceTree> {
    folders
        .iter()
        .cloned()
        .map(|folder| WorkspaceTree {
            entries: scan_workspace(&folder.path, max_depth, max_items),
            folder,
        })
        .collect()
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

pub fn search_files(trees: &[WorkspaceTree], query: &str, limit: usize) -> Vec<SearchResult> {
    let normalized = query.trim().to_ascii_lowercase();
    if normalized.is_empty() {
        return Vec::new();
    }

    let mut results = Vec::new();

    for tree in trees {
        for entry in &tree.entries {
            if entry.is_dir {
                continue;
            }

            let relative = entry
                .path
                .strip_prefix(&tree.folder.path)
                .unwrap_or(entry.path.as_path())
                .to_string_lossy()
                .replace('\\', "/");
            let haystack = format!(
                "{} {} {}",
                entry.name.to_ascii_lowercase(),
                relative.to_ascii_lowercase(),
                tree.folder.name.to_ascii_lowercase()
            );

            if !haystack.contains(&normalized) {
                continue;
            }

            results.push(SearchResult {
                root_name: tree.folder.name.clone(),
                path: entry.path.clone(),
                file_name: entry.name.clone(),
                relative_path: relative,
            });

            if results.len() >= limit {
                return results;
            }
        }
    }

    results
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

pub fn load_recent_workspaces() -> Vec<RecentWorkspace> {
    let Some(path) = recent_store_path() else {
        return Vec::new();
    };

    let Ok(source) = fs::read_to_string(path) else {
        return Vec::new();
    };

    serde_json::from_str(&source).unwrap_or_default()
}

pub fn save_recent_workspaces(items: &[RecentWorkspace]) {
    let Some(path) = recent_store_path() else {
        return;
    };

    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }

    if let Ok(serialized) = serde_json::to_string_pretty(items) {
        let _ = fs::write(path, serialized);
    }
}

pub fn register_recent_workspace(
    items: &mut Vec<RecentWorkspace>,
    kind: WorkspaceKind,
    label: String,
    path: PathBuf,
) {
    items.retain(|item| item.path != path);
    items.insert(
        0,
        RecentWorkspace {
            kind,
            label,
            path,
            last_opened: now_epoch_seconds(),
        },
    );
    items.truncate(10);
}

pub fn describe_recent(item: &RecentWorkspace) -> String {
    let prefix = match item.kind {
        WorkspaceKind::Folder => "Folder",
        WorkspaceKind::WorkspaceFile => "Workspace",
    };
    format!("{prefix}: {}", item.label)
}

fn recent_store_path() -> Option<PathBuf> {
    let base = if cfg!(target_os = "windows") {
        std::env::var_os("APPDATA").map(PathBuf::from)
    } else if let Some(path) = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from) {
        Some(path)
    } else {
        std::env::var_os("HOME")
            .map(PathBuf::from)
            .map(|home| home.join(".config"))
    }?;

    Some(base.join("open-local-coder").join("forgecode-recent.json"))
}

fn now_epoch_seconds() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recent_workspaces_are_deduplicated_and_capped() {
        let mut items = Vec::new();
        register_recent_workspace(
            &mut items,
            WorkspaceKind::Folder,
            "one".into(),
            PathBuf::from("C:/one"),
        );
        register_recent_workspace(
            &mut items,
            WorkspaceKind::Folder,
            "two".into(),
            PathBuf::from("C:/two"),
        );
        register_recent_workspace(
            &mut items,
            WorkspaceKind::Folder,
            "one-again".into(),
            PathBuf::from("C:/one"),
        );

        assert_eq!(items.len(), 2);
        assert_eq!(items[0].label, "one-again");
    }

    #[test]
    fn search_matches_relative_paths() {
        let tree = WorkspaceTree {
            folder: WorkspaceFolder {
                name: "root".into(),
                path: PathBuf::from("C:/root"),
            },
            entries: vec![FileEntry {
                path: PathBuf::from("C:/root/src/main.rs"),
                name: "main.rs".into(),
                depth: 1,
                is_dir: false,
            }],
        };

        let results = search_files(&[tree], "src/main", 10);
        assert_eq!(results.len(), 1);
        assert_eq!(results[0].relative_path, "src/main.rs");
    }
}
