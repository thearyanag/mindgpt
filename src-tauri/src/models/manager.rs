use crate::storage::paths::models_dir;
use anyhow::{Result, Context};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::fs;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelManifest {
    pub models: Vec<ModelInfo>,
    pub version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelInfo {
    pub name: String,
    pub version: String,
    pub url: String,
    pub file_name: String,
    pub size_bytes: u64,
    pub checksum: Option<String>,
    pub required: bool,
}

pub struct ModelManager;

impl ModelManager {
    /// Check if all required models are downloaded
    pub fn check_models() -> Result<ModelStatus> {
        let models_dir = models_dir();
        let manifest_path = models_dir.join("manifest.json");

        let manifest = if manifest_path.exists() {
            let content = fs::read_to_string(&manifest_path)?;
            serde_json::from_str::<ModelManifest>(&content)?
        } else {
            return Ok(ModelStatus {
                all_present: false,
                missing: vec![],
                present: vec![],
            });
        };

        let mut missing = Vec::new();
        let mut present = Vec::new();

        for model in &manifest.models {
            let model_path = models_dir.join(&model.file_name);
            if model_path.exists() {
                present.push(model.name.clone());
            } else if model.required {
                missing.push(model.name.clone());
            }
        }

        Ok(ModelStatus {
            all_present: missing.is_empty(),
            missing,
            present,
        })
    }

    /// Get default model manifest
    pub fn default_manifest() -> ModelManifest {
        ModelManifest {
            version: "1.0.0".to_string(),
            models: vec![
                ModelInfo {
                    name: "bge-small-en".to_string(),
                    version: "1.0".to_string(),
                    url: "https://huggingface.co/BAAI/bge-small-en-v1.5/resolve/main/onnx/model.onnx".to_string(),
                    file_name: "bge-small-en.onnx".to_string(),
                    size_bytes: 130_000_000, // ~130MB
                    checksum: None,
                    required: true,
                },
                ModelInfo {
                    name: "llama-3.1-8b".to_string(),
                    version: "3.1".to_string(),
                    url: "https://huggingface.co/meta-llama/Llama-3.1-8B/resolve/main/model.gguf".to_string(),
                    file_name: "llama-3.1-8b.gguf".to_string(),
                    size_bytes: 4_700_000_000, // ~4.7GB
                    checksum: None,
                    required: true,
                },
                ModelInfo {
                    name: "reranker".to_string(),
                    version: "1.0".to_string(),
                    url: "https://huggingface.co/cross-encoder/ms-marco-MiniLM-L-6-v2/resolve/main/onnx/model.onnx".to_string(),
                    file_name: "reranker.onnx".to_string(),
                    size_bytes: 90_000_000, // ~90MB
                    checksum: None,
                    required: false,
                },
            ],
        }
    }

    /// Initialize manifest file
    pub fn init_manifest() -> Result<()> {
        let models_dir = models_dir();
        fs::create_dir_all(&models_dir)?;

        let manifest = Self::default_manifest();
        let manifest_path = models_dir.join("manifest.json");
        let content = serde_json::to_string_pretty(&manifest)?;
        fs::write(&manifest_path, content)?;

        Ok(())
    }

    /// Download a model with progress callback
    pub async fn download_model(
        model_name: &str,
        progress_callback: Option<Box<dyn Fn(u64, u64) + Send>>,
    ) -> Result<()> {
        let models_dir = models_dir();
        let manifest_path = models_dir.join("manifest.json");

        // Load or create manifest
        let manifest = if manifest_path.exists() {
            let content = fs::read_to_string(&manifest_path)?;
            serde_json::from_str::<ModelManifest>(&content)?
        } else {
            Self::init_manifest()?;
            Self::default_manifest()
        };

        // Find the model
        let model = manifest.models
            .iter()
            .find(|m| m.name == model_name)
            .ok_or_else(|| anyhow::anyhow!("Model not found: {}", model_name))?;

        let model_path = models_dir.join(&model.file_name);

        // Download the model
        let client = reqwest::Client::builder()
            .build()?;

        let mut response = client.get(&model.url).send().await?;
        let total_size = response.content_length().unwrap_or(0);

        let mut file = fs::File::create(&model_path)?;
        let mut downloaded = 0u64;

        use std::io::Write;
        while let Some(chunk) = response.chunk().await? {
            file.write_all(&chunk)?;
            downloaded += chunk.len() as u64;
            // TODO: Emit progress events via Tauri events
        }

        Ok(())
    }

    /// Get model path
    pub fn get_model_path(model_name: &str) -> Result<PathBuf> {
        let models_dir = models_dir();
        let manifest_path = models_dir.join("manifest.json");

        let manifest = if manifest_path.exists() {
            let content = fs::read_to_string(&manifest_path)?;
            serde_json::from_str::<ModelManifest>(&content)?
        } else {
            return Err(anyhow::anyhow!("Manifest not found"));
        };

        let model = manifest.models
            .iter()
            .find(|m| m.name == model_name)
            .ok_or_else(|| anyhow::anyhow!("Model not found: {}", model_name))?;

        Ok(models_dir.join(&model.file_name))
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct ModelStatus {
    pub all_present: bool,
    pub missing: Vec<String>,
    pub present: Vec<String>,
}

