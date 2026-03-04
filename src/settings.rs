use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub auto_lsp_enabled: bool,
    pub auto_update_tools: bool,
    pub tool_versions: ToolVersions,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolVersions {
    pub rust_analyzer_channel: String,
    pub node_major: u32,
    pub npm_packages: BTreeMap<String, String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        let mut npm_packages = BTreeMap::new();
        npm_packages.insert("typescript-language-server".to_string(), "latest".to_string());
        npm_packages.insert("typescript".to_string(), "latest".to_string());
        npm_packages.insert("pyright".to_string(), "latest".to_string());
        npm_packages.insert(
            "vscode-langservers-extracted".to_string(),
            "latest".to_string(),
        );

        Self {
            auto_lsp_enabled: true,
            auto_update_tools: true,
            tool_versions: ToolVersions {
                rust_analyzer_channel: "latest".to_string(),
                node_major: 22,
                npm_packages,
            },
        }
    }
}

pub fn settings_path() -> Option<PathBuf> {
    let base = std::env::var_os("APPDATA").map(PathBuf::from)?;
    Some(base.join("open-local-coder").join("settings.json"))
}

pub fn load_settings() -> AppSettings {
    let Some(path) = settings_path() else {
        return AppSettings::default();
    };

    let Ok(source) = fs::read_to_string(&path) else {
        let defaults = AppSettings::default();
        save_settings(&defaults);
        return defaults;
    };

    let parsed = serde_json::from_str::<AppSettings>(&source).unwrap_or_default();
    save_settings(&parsed);
    parsed
}

pub fn save_settings(settings: &AppSettings) {
    let Some(path) = settings_path() else {
        return;
    };

    if let Some(parent) = path.parent() {
        let _ = fs::create_dir_all(parent);
    }

    if let Ok(serialized) = serde_json::to_string_pretty(settings) {
        let _ = fs::write(path, serialized);
    }
}
