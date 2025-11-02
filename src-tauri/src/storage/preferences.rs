use serde::{Deserialize, Serialize};
use crate::storage::paths::app_data_dir;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Preferences {
    pub inference_mode: String, // "offline" or "online"
    pub api_base_url: Option<String>,
    pub model_name: Option<String>, // e.g., "gpt-4", "gpt-3.5-turbo", "openrouter/model-name"
    pub debug_mode: bool,
}

impl Preferences {
    pub fn file_path() -> PathBuf {
        app_data_dir().join("preferences.json")
    }

    pub fn load() -> Self {
        let path = Self::file_path();
        if path.exists() {
            if let Ok(content) = fs::read_to_string(&path) {
                if let Ok(prefs) = serde_json::from_str::<Preferences>(&content) {
                    return prefs;
                }
            }
        }
        
        // Default preferences
        Preferences {
            inference_mode: "offline".to_string(),
            api_base_url: Some("https://api.openai.com/v1".to_string()),
            model_name: Some("gpt-4".to_string()),
            debug_mode: false,
        }
    }

    pub fn save(&self) -> anyhow::Result<()> {
        let path = Self::file_path();
        let content = serde_json::to_string_pretty(self)?;
        fs::write(&path, content)?;
        Ok(())
    }
}

