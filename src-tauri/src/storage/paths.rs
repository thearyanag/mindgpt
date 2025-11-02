use std::path::PathBuf;
use dirs;

/// Get the application data directory
/// `~/Library/Application Support/MindWeave/` on macOS
pub fn app_data_dir() -> PathBuf {
    dirs::data_dir()
        .expect("Could not find data directory")
        .join("MindWeave")
}

/// Get the models directory
/// `~/Library/Application Support/MindWeave/models/`
pub fn models_dir() -> PathBuf {
    app_data_dir().join("models")
}

/// Get the notes directory
/// `~/Documents/MindWeaveVault/notes/`
pub fn notes_dir() -> PathBuf {
    dirs::document_dir()
        .expect("Could not find documents directory")
        .join("MindWeaveVault")
        .join("notes")
}

/// Get the database path
/// `~/Library/Application Support/MindWeave/nodes.db`
pub fn db_path() -> PathBuf {
    app_data_dir().join("nodes.db")
}

/// Get the Qdrant data directory
/// `~/Library/Application Support/MindWeave/qdrant_data/`
pub fn qdrant_data_dir() -> PathBuf {
    app_data_dir().join("qdrant_data")
}

/// Get the logs directory
/// `~/Library/Application Support/MindWeave/logs/`
pub fn logs_dir() -> PathBuf {
    app_data_dir().join("logs")
}

/// Ensure all required directories exist, creating them if necessary
pub fn ensure_directories() -> anyhow::Result<()> {
    std::fs::create_dir_all(app_data_dir())?;
    std::fs::create_dir_all(models_dir())?;
    std::fs::create_dir_all(notes_dir())?;
    std::fs::create_dir_all(qdrant_data_dir())?;
    std::fs::create_dir_all(logs_dir())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_paths() {
        let app_dir = app_data_dir();
        assert!(app_dir.to_string_lossy().contains("MindWeave"));
        
        let models = models_dir();
        assert_eq!(models.parent().unwrap(), app_dir);
        assert_eq!(models.file_name().unwrap(), "models");
    }
}

