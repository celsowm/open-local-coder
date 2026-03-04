use std::collections::HashMap;
use std::fs;
use std::io::{self, Cursor};
use std::path::{Path, PathBuf};
use std::process::Command;

use serde::{Deserialize, Serialize};

use crate::settings::AppSettings;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum LanguageKind {
    Rust,
    TypeScript,
    Python,
    Json,
}

#[derive(Debug, Clone)]
pub struct ServerDescriptor {
    pub kind: LanguageKind,
    pub display_name: &'static str,
    pub supports_pull_diagnostics: bool,
}

#[derive(Debug, Clone, Default)]
pub struct ToolchainState {
    resolved: HashMap<LanguageKind, ToolchainReady>,
}

impl ToolchainState {
    pub fn get(&self, kind: LanguageKind) -> Option<&ToolchainReady> {
        self.resolved.get(&kind)
    }

    pub fn set(&mut self, kind: LanguageKind, ready: ToolchainReady) {
        self.resolved.insert(kind, ready);
    }

    pub fn clear(&mut self) {
        self.resolved.clear();
    }
}

#[derive(Debug, Clone)]
pub struct ResolvedServerCommand {
    pub program: PathBuf,
    pub args: Vec<String>,
    pub env: HashMap<String, String>,
}

#[derive(Debug, Clone)]
pub struct ToolchainReady {
    pub descriptor: ServerDescriptor,
    pub command: ResolvedServerCommand,
}

#[derive(Debug, Serialize, Deserialize)]
struct ToolManifest {
    rust_analyzer_channel: String,
    node_major: u32,
}

pub fn supported_language_list() -> &'static str {
    "Rust, JavaScript/TypeScript, Python, and JSON"
}

pub fn detect_language_kind(path: &Path) -> Option<LanguageKind> {
    match path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_ascii_lowercase())
        .as_deref()
    {
        Some("rs") => Some(LanguageKind::Rust),
        Some("js" | "jsx" | "ts" | "tsx" | "mjs" | "cjs" | "mts" | "cts") => {
            Some(LanguageKind::TypeScript)
        }
        Some("py") => Some(LanguageKind::Python),
        Some("json") => Some(LanguageKind::Json),
        _ => None,
    }
}

pub fn language_name(kind: LanguageKind) -> &'static str {
    match kind {
        LanguageKind::Rust => "Rust",
        LanguageKind::TypeScript => "JavaScript/TypeScript",
        LanguageKind::Python => "Python",
        LanguageKind::Json => "JSON",
    }
}

pub fn descriptor_for(kind: LanguageKind) -> ServerDescriptor {
    match kind {
        LanguageKind::Rust => ServerDescriptor {
            kind,
            display_name: "rust-analyzer",
            supports_pull_diagnostics: true,
        },
        LanguageKind::TypeScript => ServerDescriptor {
            kind,
            display_name: "typescript-language-server",
            supports_pull_diagnostics: false,
        },
        LanguageKind::Python => ServerDescriptor {
            kind,
            display_name: "pyright-langserver",
            supports_pull_diagnostics: false,
        },
        LanguageKind::Json => ServerDescriptor {
            kind,
            display_name: "vscode-json-language-server",
            supports_pull_diagnostics: false,
        },
    }
}

pub fn tools_root() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA").map(PathBuf::from)?;
    Some(base.join("open-local-coder").join("tools"))
}

fn node_root(root: &Path) -> PathBuf {
    root.join("node")
}

fn servers_root(root: &Path) -> PathBuf {
    root.join("servers")
}

fn npm_prefix(root: &Path) -> PathBuf {
    servers_root(root).join("npm")
}

fn manifest_path(root: &Path) -> PathBuf {
    root.join("manifest.json")
}

pub fn ensure_toolchain(kind: LanguageKind, settings: &AppSettings) -> Result<ToolchainReady, String> {
    if !cfg!(target_os = "windows") {
        return Err("Auto setup is currently implemented for Windows only.".to_string());
    }

    let Some(root) = tools_root() else {
        return Err("APPDATA was not available to resolve tool cache path.".to_string());
    };

    fs::create_dir_all(&root).map_err(|e| format!("failed creating tools root: {e}"))?;

    let manifest = ToolManifest {
        rust_analyzer_channel: settings.tool_versions.rust_analyzer_channel.clone(),
        node_major: settings.tool_versions.node_major,
    };

    if settings.auto_update_tools {
        write_manifest(&root, &manifest)?;
    }

    match kind {
        LanguageKind::Rust => ensure_rust_analyzer(&root, &manifest),
        LanguageKind::TypeScript => ensure_node_servers(&root, settings, "typescript-language-server.cmd"),
        LanguageKind::Python => ensure_node_servers(&root, settings, "pyright-langserver.cmd"),
        LanguageKind::Json => ensure_node_servers(&root, settings, "vscode-json-language-server.cmd"),
    }
}

fn ensure_rust_analyzer(root: &Path, manifest: &ToolManifest) -> Result<ToolchainReady, String> {
    let bin_dir = servers_root(root).join("rust");
    fs::create_dir_all(&bin_dir).map_err(|e| format!("failed creating rust tool dir: {e}"))?;

    let exe = bin_dir.join("rust-analyzer.exe");
    if !exe.exists() {
        let url = if manifest.rust_analyzer_channel.eq_ignore_ascii_case("latest") {
            "https://github.com/rust-lang/rust-analyzer/releases/latest/download/rust-analyzer-x86_64-pc-windows-msvc.exe".to_string()
        } else {
            format!(
                "https://github.com/rust-lang/rust-analyzer/releases/download/{}/rust-analyzer-x86_64-pc-windows-msvc.exe",
                manifest.rust_analyzer_channel
            )
        };

        download_to_path(&url, &exe)?;
    }

    Ok(ToolchainReady {
        descriptor: descriptor_for(LanguageKind::Rust),
        command: ResolvedServerCommand {
            program: exe,
            args: Vec::new(),
            env: HashMap::new(),
        },
    })
}

fn ensure_node_servers(
    root: &Path,
    settings: &AppSettings,
    bin_name: &str,
) -> Result<ToolchainReady, String> {
    let node_dir = ensure_portable_node(root, settings.tool_versions.node_major)?;
    let prefix = npm_prefix(root);
    fs::create_dir_all(&prefix).map_err(|e| format!("failed creating npm prefix: {e}"))?;

    let bins_dir = prefix.join("node_modules").join(".bin");
    let all_bins_present = bins_dir.join("typescript-language-server.cmd").exists()
        && bins_dir.join("pyright-langserver.cmd").exists()
        && bins_dir.join("vscode-json-language-server.cmd").exists();

    if settings.auto_update_tools || !all_bins_present {
        ensure_npm_packages(&node_dir, &prefix, settings)?;
    }

    let bin = prefix.join("node_modules").join(".bin").join(bin_name);
    if !bin.exists() {
        return Err(format!("expected language server launcher was not found: {}", bin.display()));
    }

    let wrappers_dir = servers_root(root).join("bin");
    fs::create_dir_all(&wrappers_dir).map_err(|e| format!("failed creating wrapper dir: {e}"))?;
    let wrapper = wrappers_dir.join(bin_name);
    write_wrapper(&wrapper, &bin)?;

    let mut env = HashMap::new();
    let path = std::env::var("PATH").unwrap_or_default();
    env.insert(
        "PATH".to_string(),
        format!("{};{path}", node_dir.display()),
    );

    let kind = match bin_name {
        "typescript-language-server.cmd" => LanguageKind::TypeScript,
        "pyright-langserver.cmd" => LanguageKind::Python,
        "vscode-json-language-server.cmd" => LanguageKind::Json,
        _ => LanguageKind::TypeScript,
    };

    Ok(ToolchainReady {
        descriptor: descriptor_for(kind),
        command: ResolvedServerCommand {
            program: wrapper,
            args: Vec::new(),
            env,
        },
    })
}

fn write_wrapper(wrapper: &Path, target_cmd: &Path) -> Result<(), String> {
    let body = format!("@echo off\r\n\"{}\" --stdio %*\r\n", target_cmd.display());
    fs::write(wrapper, body).map_err(|e| format!("failed writing wrapper {}: {e}", wrapper.display()))
}

fn ensure_npm_packages(node_dir: &Path, prefix: &Path, settings: &AppSettings) -> Result<(), String> {
    let package_json = prefix.join("package.json");
    if !package_json.exists() {
        fs::write(
            &package_json,
            "{\n  \"name\": \"open-local-coder-tools\",\n  \"private\": true\n}\n",
        )
        .map_err(|e| format!("failed writing npm package.json: {e}"))?;
    }

    let node = node_dir.join("node.exe");
    let npm_cli = node_dir.join("node_modules").join("npm").join("bin").join("npm-cli.js");
    if !npm_cli.exists() {
        return Err(format!("npm-cli.js was not found in portable node runtime: {}", npm_cli.display()));
    }

    let mut install_args = vec![
        npm_cli.to_string_lossy().to_string(),
        "install".to_string(),
        "--silent".to_string(),
        "--prefix".to_string(),
        prefix.to_string_lossy().to_string(),
    ];

    for (name, version) in &settings.tool_versions.npm_packages {
        install_args.push(format!("{name}@{version}"));
    }

    let status = Command::new(&node)
        .args(&install_args)
        .status()
        .map_err(|e| format!("failed to run npm install: {e}"))?;

    if !status.success() {
        return Err("npm install for language servers failed.".to_string());
    }

    Ok(())
}

fn ensure_portable_node(root: &Path, node_major: u32) -> Result<PathBuf, String> {
    let node_dir = node_root(root);
    let node_exe = node_dir.join("node.exe");
    if node_exe.exists() {
        return Ok(node_dir);
    }

    fs::create_dir_all(&node_dir).map_err(|e| format!("failed creating node dir: {e}"))?;

    let node_version = latest_node_version(node_major)?;
    let archive_name = format!("node-{node_version}-win-x64.zip");
    let url = format!("https://nodejs.org/dist/{node_version}/{archive_name}");
    let bytes = download_bytes(&url)?;

    unzip_single_root_to(&bytes, &node_dir)
        .map_err(|e| format!("failed extracting node runtime archive: {e}"))?;

    if !node_exe.exists() {
        return Err(format!(
            "portable node runtime extraction completed but node.exe is missing: {}",
            node_exe.display()
        ));
    }

    Ok(node_dir)
}

fn latest_node_version(node_major: u32) -> Result<String, String> {
    let index = download_bytes("https://nodejs.org/dist/index.json")?;
    let value: serde_json::Value = serde_json::from_slice(&index)
        .map_err(|e| format!("failed parsing node index.json: {e}"))?;

    let arr = value
        .as_array()
        .ok_or_else(|| "node index.json did not return an array".to_string())?;

    for item in arr {
        let Some(version) = item.get("version").and_then(serde_json::Value::as_str) else {
            continue;
        };

        if version.starts_with(&format!("v{node_major}.")) {
            return Ok(version.to_string());
        }
    }

    Err(format!("could not find a Node.js v{node_major}.x release in index.json"))
}

fn write_manifest(root: &Path, manifest: &ToolManifest) -> Result<(), String> {
    let path = manifest_path(root);
    let body = serde_json::to_string_pretty(manifest)
        .map_err(|e| format!("failed serializing tool manifest: {e}"))?;
    fs::write(path, body).map_err(|e| format!("failed writing tool manifest: {e}"))
}

fn download_bytes(url: &str) -> Result<Vec<u8>, String> {
    let response = reqwest::blocking::get(url)
        .map_err(|e| format!("request failed for {url}: {e}"))?
        .error_for_status()
        .map_err(|e| format!("request failed for {url}: {e}"))?;

    response
        .bytes()
        .map(|bytes| bytes.to_vec())
        .map_err(|e| format!("failed reading response body for {url}: {e}"))
}

fn download_to_path(url: &str, dest: &Path) -> Result<(), String> {
    let bytes = download_bytes(url)?;
    fs::write(dest, bytes).map_err(|e| format!("failed writing {}: {e}", dest.display()))
}

fn unzip_single_root_to(bytes: &[u8], destination: &Path) -> io::Result<()> {
    let reader = Cursor::new(bytes);
    let mut archive = zip::ZipArchive::new(reader)?;

    for i in 0..archive.len() {
        let mut file = archive.by_index(i)?;
        let name = file.name().replace('\\', "/");
        let mut parts = name.split('/');
        let _root = parts.next();
        let relative = parts.collect::<Vec<_>>().join("/");

        if relative.is_empty() {
            continue;
        }

        let out_path = destination.join(relative);

        if file.is_dir() {
            fs::create_dir_all(&out_path)?;
            continue;
        }

        if let Some(parent) = out_path.parent() {
            fs::create_dir_all(parent)?;
        }

        let mut out = fs::File::create(&out_path)?;
        io::copy(&mut file, &mut out)?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{detect_language_kind, language_name, supported_language_list, LanguageKind};

    #[test]
    fn detects_supported_extensions() {
        assert_eq!(detect_language_kind(Path::new("main.rs")), Some(LanguageKind::Rust));
        assert_eq!(detect_language_kind(Path::new("file.ts")), Some(LanguageKind::TypeScript));
        assert_eq!(detect_language_kind(Path::new("file.py")), Some(LanguageKind::Python));
        assert_eq!(detect_language_kind(Path::new("file.json")), Some(LanguageKind::Json));
        assert_eq!(detect_language_kind(Path::new("README.md")), None);
    }

    #[test]
    fn exposes_human_labels() {
        assert_eq!(language_name(LanguageKind::Rust), "Rust");
        assert!(supported_language_list().contains("Python"));
    }
}
