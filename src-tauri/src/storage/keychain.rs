use anyhow::Result;

/// Keychain storage for macOS (stub implementation)
/// TODO: Integrate with macOS Keychain Services
pub struct KeychainStorage;

impl KeychainStorage {
    /// Store an API key in the keychain
    pub fn store_api_key(service: &str, key: &str) -> Result<()> {
        // TODO: Use macOS Keychain Services API
        // For now, store in a secure file (not production-ready)
        let keychain_dir = crate::storage::paths::app_data_dir().join("keychain");
        std::fs::create_dir_all(&keychain_dir)?;
        
        let key_path = keychain_dir.join(format!("{}.key", service));
        std::fs::write(&key_path, key)?;
        
        // Set restrictive permissions (macOS)
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mut perms = std::fs::metadata(&key_path)?.permissions();
            perms.set_mode(0o600); // Read/write for owner only
            std::fs::set_permissions(&key_path, perms)?;
        }
        
        Ok(())
    }

    /// Retrieve an API key from the keychain
    pub fn get_api_key(service: &str) -> Result<Option<String>> {
        // TODO: Use macOS Keychain Services API
        let keychain_dir = crate::storage::paths::app_data_dir().join("keychain");
        let key_path = keychain_dir.join(format!("{}.key", service));
        
        if key_path.exists() {
            let key = std::fs::read_to_string(&key_path)?;
            Ok(Some(key.trim().to_string()))
        } else {
            Ok(None)
        }
    }

    /// Delete an API key from the keychain
    pub fn delete_api_key(service: &str) -> Result<()> {
        let keychain_dir = crate::storage::paths::app_data_dir().join("keychain");
        let key_path = keychain_dir.join(format!("{}.key", service));
        
        if key_path.exists() {
            std::fs::remove_file(&key_path)?;
        }
        
        Ok(())
    }
}

