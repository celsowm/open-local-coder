use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};

use serde_json::{json, Value};

#[derive(Debug, Clone, Default)]
pub struct LspPanelState {
    pub connected: bool,
    pub server_label: String,
    pub notes: Vec<String>,
    pub hover_preview: Option<String>,
    pub definition_preview: Option<String>,
    pub diagnostics: Vec<String>,
}

pub struct LanguageServerClient {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    next_id: u64,
    versions: HashMap<String, i32>,
    published_diagnostics: HashMap<String, Vec<String>>,
    kind: ServerKind,
    pub server_label: String,
    pub root_uri: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ServerKind {
    Rust,
    TypeScript,
    Python,
    Json,
}

#[derive(Debug, Clone, Copy)]
struct ServerConfig {
    kind: ServerKind,
    command: &'static str,
    args: &'static [&'static str],
    display_name: &'static str,
    supports_pull_diagnostics: bool,
}

impl LanguageServerClient {
    pub fn start(root: &Path, path: &Path) -> Result<(Self, LspPanelState), String> {
        let config = config_for_path(path)
            .ok_or_else(|| format!("No language server integration is configured for {}.", language_id(path)))?;

        let mut child = Command::new(config.command)
            .args(config.args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| format!("failed to spawn {}: {error}", config.display_name))?;

        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| format!("{} stdin pipe was unavailable", config.display_name))?;

        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| format!("{} stdout pipe was unavailable", config.display_name))?;

        let root_uri = path_to_file_uri(root);
        let mut client = Self {
            child,
            stdin,
            stdout: BufReader::new(stdout),
            next_id: 1,
            versions: HashMap::new(),
            published_diagnostics: HashMap::new(),
            kind: config.kind,
            server_label: config.display_name.to_string(),
            root_uri,
        };

        let initialize_id = client.alloc_id();
        let root_uri = client.root_uri.clone();
        let initialize = json!({
            "jsonrpc": "2.0",
            "id": initialize_id,
            "method": "initialize",
            "params": {
                "processId": null,
                "clientInfo": {
                    "name": "ForgeCode",
                    "version": "0.6.0"
                },
                "rootUri": root_uri,
                "capabilities": {
                    "textDocument": {
                        "hover": { "contentFormat": ["markdown", "plaintext"] },
                        "definition": { "linkSupport": true },
                        "diagnostic": {}
                    },
                    "workspace": {
                        "workspaceFolders": true
                    }
                },
                "workspaceFolders": [
                    {
                        "uri": root_uri,
                        "name": "workspace"
                    }
                ]
            }
        });

        client.write_message(&initialize)?;
        let response = client.read_message()?;

        if let Some(server_info) = response
            .get("result")
            .and_then(|result| result.get("serverInfo"))
            .and_then(|server| server.get("name"))
            .and_then(Value::as_str)
        {
            client.server_label = server_info.to_string();
        }

        client.write_message(&json!({
            "jsonrpc": "2.0",
            "method": "initialized",
            "params": {}
        }))?;

        let panel = LspPanelState {
            connected: true,
            server_label: client.server_label.clone(),
            notes: vec![
                format!("Connected to {} for {}.", client.server_label, client.kind.language_label()),
                "Persistent stdio JSON-RPC session is live.".to_string(),
            ],
            hover_preview: Some(pretty_json(&response)),
            definition_preview: None,
            diagnostics: Vec::new(),
        };

        Ok((client, panel))
    }

    pub fn stop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }

    pub fn supports_path(&self, path: &Path) -> bool {
        detect_server_kind(path) == Some(self.kind)
    }

    pub fn language_label(&self) -> &'static str {
        self.kind.language_label()
    }

    pub fn sync_document(&mut self, path: &Path, text: &str) -> Result<i32, String> {
        let uri = path_to_file_uri(path);

        if let Some(version) = self.versions.get_mut(&uri) {
            *version += 1;
            let current_version = *version;

            self.write_message(&json!({
                "jsonrpc": "2.0",
                "method": "textDocument/didChange",
                "params": {
                    "textDocument": {
                        "uri": uri,
                        "version": current_version
                    },
                    "contentChanges": [
                        { "text": text }
                    ]
                }
            }))?;

            Ok(current_version)
        } else {
            self.versions.insert(uri.clone(), 1);

            self.write_message(&json!({
                "jsonrpc": "2.0",
                "method": "textDocument/didOpen",
                "params": {
                    "textDocument": {
                        "uri": uri,
                        "languageId": language_id(path),
                        "version": 1,
                        "text": text
                    }
                }
            }))?;

            Ok(1)
        }
    }

    pub fn hover(
        &mut self,
        path: &Path,
        text: &str,
        line: usize,
        column: usize,
    ) -> Result<String, String> {
        self.sync_document(path, text)?;
        let response = self.send_request(
            "textDocument/hover",
            json!({
                "textDocument": { "uri": path_to_file_uri(path) },
                "position": { "line": line, "character": column }
            }),
        )?;

        Ok(parse_hover(&response))
    }

    pub fn definition(
        &mut self,
        path: &Path,
        text: &str,
        line: usize,
        column: usize,
    ) -> Result<String, String> {
        self.sync_document(path, text)?;
        let response = self.send_request(
            "textDocument/definition",
            json!({
                "textDocument": { "uri": path_to_file_uri(path) },
                "position": { "line": line, "character": column }
            }),
        )?;

        Ok(parse_definition(&response))
    }

    pub fn diagnostics(&mut self, path: &Path, text: &str) -> Result<Vec<String>, String> {
        self.sync_document(path, text)?;
        let uri = path_to_file_uri(path);

        if self.kind.supports_pull_diagnostics() {
            let response = self.send_request(
                "textDocument/diagnostic",
                json!({
                    "textDocument": { "uri": uri }
                }),
            )?;

            let items = parse_diagnostics(&response);
            if !items.is_empty() {
                self.published_diagnostics.insert(uri, items.clone());
            }
            return Ok(items);
        }

        let _ = self.send_request(
            "textDocument/documentSymbol",
            json!({
                "textDocument": { "uri": uri.clone() }
            }),
        );

        Ok(self
            .published_diagnostics
            .get(&uri)
            .cloned()
            .unwrap_or_else(|| {
                vec![format!(
                    "{} has not published diagnostics for the focused document yet.",
                    self.server_label
                )]
            }))
    }

    fn send_request(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let id = self.alloc_id();

        let request = json!({
            "jsonrpc": "2.0",
            "id": id,
            "method": method,
            "params": params
        });

        self.write_message(&request)?;

        loop {
            let message = self.read_message()?;

            if message.get("id").and_then(Value::as_u64) == Some(id) {
                if let Some(error) = message.get("error") {
                    return Err(format_rpc_error(error));
                }

                return Ok(message);
            }

            if message.get("method").is_some() && message.get("id").is_some() {
                let request_id = message.get("id").cloned().unwrap_or(Value::Null);
                self.write_message(&json!({
                    "jsonrpc": "2.0",
                    "id": request_id,
                    "result": null
                }))?;
            }
        }
    }

    fn alloc_id(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn write_message(&mut self, value: &Value) -> Result<(), String> {
        let body =
            serde_json::to_string(value).map_err(|error| format!("json encode failed: {error}"))?;
        let header = format!("Content-Length: {}\r\n\r\n", body.len());

        self.stdin
            .write_all(header.as_bytes())
            .map_err(|error| format!("failed to write LSP header: {error}"))?;
        self.stdin
            .write_all(body.as_bytes())
            .map_err(|error| format!("failed to write LSP body: {error}"))?;
        self.stdin
            .flush()
            .map_err(|error| format!("failed to flush LSP request: {error}"))
    }

    fn read_message(&mut self) -> Result<Value, String> {
        let mut content_length = None;

        loop {
            let mut line = String::new();
            let read = self
                .stdout
                .read_line(&mut line)
                .map_err(|error| format!("failed reading LSP header: {error}"))?;

            if read == 0 {
                return Err(format!("{} closed stdout", self.server_label));
            }

            let trimmed = line.trim_end_matches(['\r', '\n']);

            if trimmed.is_empty() {
                break;
            }

            if let Some(length) = trimmed.strip_prefix("Content-Length:") {
                let parsed = length
                    .trim()
                    .parse::<usize>()
                    .map_err(|error| format!("invalid Content-Length header: {error}"))?;
                content_length = Some(parsed);
            }
        }

        let Some(content_length) = content_length else {
            return Err("missing Content-Length header in LSP response".to_string());
        };

        let mut body = vec![0_u8; content_length];
        self.stdout
            .read_exact(&mut body)
            .map_err(|error| format!("failed reading LSP body: {error}"))?;

        let message = serde_json::from_slice::<Value>(&body)
            .map_err(|error| format!("invalid JSON-RPC payload: {error}"))?;
        self.capture_message(&message);
        Ok(message)
    }

    fn capture_message(&mut self, message: &Value) {
        let Some("textDocument/publishDiagnostics") = message.get("method").and_then(Value::as_str) else {
            return;
        };

        let Some(params) = message.get("params") else {
            return;
        };

        let Some(uri) = params.get("uri").and_then(Value::as_str) else {
            return;
        };

        let diagnostics = params
            .get("diagnostics")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default();

        let mut lines = Vec::new();
        for item in diagnostics.into_iter().take(16) {
            let message = item
                .get("message")
                .and_then(Value::as_str)
                .unwrap_or("diagnostic");

            let severity = item
                .get("severity")
                .and_then(Value::as_u64)
                .map(severity_label)
                .unwrap_or("info");

            let source = item.get("source").and_then(Value::as_str).unwrap_or("lsp");

            let (line, col) = item
                .get("range")
                .and_then(|range| range.get("start"))
                .map(range_start)
                .unwrap_or((1, 1));

            lines.push(format!("{source} {severity} at L{line}:C{col} - {message}"));
        }

        self.published_diagnostics.insert(uri.to_string(), lines);
    }
}

pub fn file_ready(path: &Path) -> bool {
    detect_server_kind(path).is_some()
}

pub fn rust_file_ready(path: &Path) -> bool {
    detect_server_kind(path) == Some(ServerKind::Rust)
}

pub fn server_label_for_path(path: &Path) -> Option<&'static str> {
    config_for_path(path).map(|config| config.display_name)
}

pub fn language_name(path: &Path) -> Option<&'static str> {
    detect_server_kind(path).map(ServerKind::language_label)
}

pub fn supported_language_list() -> &'static str {
    "Rust, JavaScript/TypeScript, Python, and JSON"
}

pub fn enrich_with_fallback(panel: &mut LspPanelState, fallback_lines: &[String]) {
    if panel.diagnostics.is_empty() && !fallback_lines.is_empty() {
        panel
            .notes
            .push("LSP diagnostics were empty; showing fallback diagnostics.".to_string());
        panel.diagnostics = fallback_lines.to_vec();
    }
}

fn detect_server_kind(path: &Path) -> Option<ServerKind> {
    match path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_ascii_lowercase())
        .as_deref()
    {
        Some("rs") => Some(ServerKind::Rust),
        Some("js" | "jsx" | "ts" | "tsx" | "mjs" | "cjs" | "mts" | "cts") => {
            Some(ServerKind::TypeScript)
        }
        Some("py") => Some(ServerKind::Python),
        Some("json") => Some(ServerKind::Json),
        _ => None,
    }
}

fn config_for_path(path: &Path) -> Option<ServerConfig> {
    detect_server_kind(path).map(config_for_kind)
}

impl ServerKind {
    fn language_label(self) -> &'static str {
        match self {
            Self::Rust => "Rust",
            Self::TypeScript => "JavaScript/TypeScript",
            Self::Python => "Python",
            Self::Json => "JSON",
        }
    }

    fn supports_pull_diagnostics(self) -> bool {
        config_for_kind(self).supports_pull_diagnostics
    }
}

fn config_for_kind(kind: ServerKind) -> ServerConfig {
    match kind {
        ServerKind::Rust => ServerConfig {
            kind,
            command: "rust-analyzer",
            args: &[],
            display_name: "rust-analyzer",
            supports_pull_diagnostics: true,
        },
        ServerKind::TypeScript => ServerConfig {
            kind,
            command: "typescript-language-server",
            args: &["--stdio"],
            display_name: "typescript-language-server",
            supports_pull_diagnostics: false,
        },
        ServerKind::Python => ServerConfig {
            kind,
            command: "pyright-langserver",
            args: &["--stdio"],
            display_name: "pyright-langserver",
            supports_pull_diagnostics: false,
        },
        ServerKind::Json => ServerConfig {
            kind,
            command: "vscode-json-language-server",
            args: &["--stdio"],
            display_name: "vscode-json-language-server",
            supports_pull_diagnostics: false,
        },
    }
}

fn format_rpc_error(error: &Value) -> String {
    let message = error
        .get("message")
        .and_then(Value::as_str)
        .unwrap_or("Unknown JSON-RPC error");

    if let Some(code) = error.get("code").and_then(Value::as_i64) {
        format!("{message} (code {code})")
    } else {
        message.to_string()
    }
}

fn parse_hover(response: &Value) -> String {
    let Some(result) = response.get("result") else {
        return "No hover payload returned.".to_string();
    };

    if result.is_null() {
        return "No hover information at the current cursor.".to_string();
    }

    let Some(contents) = result.get("contents") else {
        return pretty_json(result);
    };

    if let Some(text) = hover_contents_to_string(contents) {
        text
    } else {
        pretty_json(contents)
    }
}

fn hover_contents_to_string(value: &Value) -> Option<String> {
    if let Some(text) = value.as_str() {
        return Some(text.to_string());
    }

    if let Some(markup) = value.get("value").and_then(Value::as_str) {
        return Some(markup.to_string());
    }

    if let Some(array) = value.as_array() {
        let mut parts = Vec::new();
        for item in array {
            if let Some(text) = hover_contents_to_string(item) {
                parts.push(text);
            }
        }
        if !parts.is_empty() {
            return Some(parts.join("\n\n"));
        }
    }

    None
}

fn parse_definition(response: &Value) -> String {
    let Some(result) = response.get("result") else {
        return "No definition payload returned.".to_string();
    };

    if result.is_null() {
        return "No definition target found.".to_string();
    }

    let mut lines = Vec::new();

    if let Some(items) = result.as_array() {
        for item in items.iter().take(8) {
            lines.push(format_location_like(item));
        }
    } else {
        lines.push(format_location_like(result));
    }

    lines.retain(|line| !line.is_empty());

    if lines.is_empty() {
        pretty_json(result)
    } else {
        lines.join("\n")
    }
}

fn parse_diagnostics(response: &Value) -> Vec<String> {
    let Some(result) = response.get("result") else {
        return Vec::new();
    };

    let items = result
        .get("items")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    if items.is_empty() {
        return Vec::new();
    }

    let mut out = Vec::new();

    for item in items.into_iter().take(16) {
        let message = item
            .get("message")
            .and_then(Value::as_str)
            .unwrap_or("diagnostic");

        let severity = item
            .get("severity")
            .and_then(Value::as_u64)
            .map(severity_label)
            .unwrap_or("info");

        let source = item.get("source").and_then(Value::as_str).unwrap_or("lsp");

        let (line, col) = item
            .get("range")
            .and_then(|range| range.get("start"))
            .map(range_start)
            .unwrap_or((1, 1));

        out.push(format!("{source} {severity} at L{line}:C{col} - {message}"));
    }

    out
}

fn range_start(value: &Value) -> (usize, usize) {
    let line = value.get("line").and_then(Value::as_u64).unwrap_or(0) as usize + 1;
    let col = value.get("character").and_then(Value::as_u64).unwrap_or(0) as usize + 1;
    (line, col)
}

fn severity_label(value: u64) -> &'static str {
    match value {
        1 => "error",
        2 => "warning",
        3 => "info",
        4 => "hint",
        _ => "info",
    }
}

fn format_location_like(value: &Value) -> String {
    let uri = value
        .get("targetUri")
        .or_else(|| value.get("uri"))
        .and_then(Value::as_str)
        .unwrap_or("unknown-uri");

    let start = value
        .get("targetSelectionRange")
        .or_else(|| value.get("range"))
        .and_then(|range| range.get("start"))
        .map(range_start)
        .unwrap_or((1, 1));

    format!("{uri} @ L{}:C{}", start.0, start.1)
}

fn language_id(path: &Path) -> &'static str {
    match path
        .extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.to_ascii_lowercase())
        .as_deref()
    {
        Some("rs") => "rust",
        Some("toml") => "toml",
        Some("json") => "json",
        Some("ts" | "tsx" | "mts" | "cts") => "typescript",
        Some("js" | "jsx" | "mjs" | "cjs") => "javascript",
        Some("py") => "python",
        _ => "plaintext",
    }
}

fn path_to_file_uri(path: &Path) -> String {
    let path = if path.is_absolute() {
        PathBuf::from(path)
    } else {
        std::env::current_dir()
            .unwrap_or_else(|_| PathBuf::from("."))
            .join(path)
    };

    let mut uri = String::from("file://");

    let display = path.to_string_lossy().replace('\\', "/");

    if !display.starts_with('/') {
        uri.push('/');
    }

    uri.push_str(&display);
    uri
}

pub fn pretty_json(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_else(|_| value.to_string())
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{file_ready, language_name, rust_file_ready, server_label_for_path};

    #[test]
    fn detects_supported_servers_by_extension() {
        assert!(file_ready(Path::new("main.rs")));
        assert!(file_ready(Path::new("index.ts")));
        assert!(file_ready(Path::new("app.js")));
        assert!(file_ready(Path::new("tool.py")));
        assert!(file_ready(Path::new("config.json")));
        assert!(!file_ready(Path::new("README.md")));
    }

    #[test]
    fn rust_detection_stays_specific() {
        assert!(rust_file_ready(Path::new("main.rs")));
        assert!(!rust_file_ready(Path::new("index.ts")));
    }

    #[test]
    fn exposes_language_and_server_labels() {
        assert_eq!(language_name(Path::new("main.rs")), Some("Rust"));
        assert_eq!(
            server_label_for_path(Path::new("index.ts")),
            Some("typescript-language-server")
        );
    }
}
