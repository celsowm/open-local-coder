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

pub struct RustAnalyzerClient {
    child: Child,
    stdin: ChildStdin,
    stdout: BufReader<ChildStdout>,
    next_id: u64,
    versions: HashMap<String, i32>,
    pub server_label: String,
    pub root_uri: String,
}

impl RustAnalyzerClient {
    pub fn start(root: &Path) -> Result<(Self, LspPanelState), String> {
        let mut child = Command::new("rust-analyzer")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(|error| format!("failed to spawn rust-analyzer: {error}"))?;

        let stdin = child
            .stdin
            .take()
            .ok_or_else(|| "rust-analyzer stdin pipe was unavailable".to_string())?;

        let stdout = child
            .stdout
            .take()
            .ok_or_else(|| "rust-analyzer stdout pipe was unavailable".to_string())?;

        let root_uri = path_to_file_uri(root);
        let mut client = Self {
            child,
            stdin,
            stdout: BufReader::new(stdout),
            next_id: 1,
            versions: HashMap::new(),
            server_label: "rust-analyzer".to_string(),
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
                    "name": "ForgeCode v4",
                    "version": "0.4.0"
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
                format!("Connected to {}.", client.server_label),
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
        let response = self.send_request(
            "textDocument/diagnostic",
            json!({
                "textDocument": { "uri": path_to_file_uri(path) }
            }),
        )?;

        Ok(parse_diagnostics(&response))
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
                return Ok(message);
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
                return Err("rust-analyzer closed stdout".to_string());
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

        serde_json::from_slice::<Value>(&body)
            .map_err(|error| format!("invalid JSON-RPC payload: {error}"))
    }
}

pub fn file_ready(path: &Path) -> bool {
    path.extension()
        .and_then(|ext| ext.to_str())
        .map(|ext| ext.eq_ignore_ascii_case("rs"))
        .unwrap_or(false)
}

pub fn enrich_with_fallback(panel: &mut LspPanelState, fallback_lines: &[String]) {
    if panel.diagnostics.is_empty() {
        panel
            .notes
            .push("LSP diagnostics were empty; showing cargo check fallback.".to_string());
        panel.diagnostics = fallback_lines.to_vec();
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
        return vec!["No diagnostic result payload returned.".to_string()];
    };

    let items = result
        .get("items")
        .and_then(Value::as_array)
        .cloned()
        .unwrap_or_default();

    if items.is_empty() {
        return vec!["No LSP diagnostics for the focused document.".to_string()];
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

        out.push(format!("{source} {severity} at L{line}:C{col} — {message}"));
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
        .unwrap_or_default()
    {
        "rs" => "rust",
        "toml" => "toml",
        "json" => "json",
        "ts" => "typescript",
        "js" => "javascript",
        "py" => "python",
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
