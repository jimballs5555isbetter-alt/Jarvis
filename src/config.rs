use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};
use thiserror::Error;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(default)]
pub struct AppConfig {
    /// OpenAI-compatible API root, for example https://api.openai.com/v1.
    pub api_base_url: String,
    pub model: String,
    /// Name of the environment variable containing the API key.
    pub api_key_env: String,
    pub system_prompt: String,
    pub request_timeout_seconds: u64,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            api_base_url: "http://127.0.0.1:11434/v1".into(),
            model: "qwen2.5:3b".into(),
            api_key_env: "APEX_AI_API_KEY".into(),
            system_prompt: "You are APEX AI, a helpful and accurate assistant.".into(),
            request_timeout_seconds: 90,
        }
    }
}

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("Could not locate the user configuration directory")]
    NoConfigDirectory,
    #[error("Could not read or write configuration: {0}")]
    Io(#[from] std::io::Error),
    #[error("Configuration file is invalid: {0}")]
    Json(#[from] serde_json::Error),
}

impl AppConfig {
    pub fn path() -> Result<PathBuf, ConfigError> {
        let root = dirs::config_dir().ok_or(ConfigError::NoConfigDirectory)?;
        Ok(root.join("apex-ai").join("config.json"))
    }

    pub fn load() -> Result<Self, ConfigError> {
        let path = Self::path()?;
        if !path.exists() {
            return Ok(Self::default());
        }
        let contents = fs::read_to_string(path)?;
        Ok(serde_json::from_str(&contents)?)
    }

    pub fn save(&self) -> Result<(), ConfigError> {
        let path = Self::path()?;
        let parent = path.parent().ok_or(ConfigError::NoConfigDirectory)?;
        fs::create_dir_all(parent)?;
        let contents = serde_json::to_string_pretty(self)?;
        let temporary = path.with_extension("json.tmp");
        fs::write(&temporary, contents)?;
        set_private_file_permissions(&temporary)?;
        fs::rename(temporary, path)?;
        Ok(())
    }

    pub fn api_key(&self) -> Option<String> {
        std::env::var(&self.api_key_env)
            .ok()
            .filter(|value| !value.trim().is_empty())
    }

    pub fn validate(&self) -> Result<(), &'static str> {
        let url = reqwest::Url::parse(&self.api_base_url)
            .map_err(|_| "The API base URL is not a valid URL")?;
        if !matches!(url.scheme(), "https" | "http") {
            return Err("The API URL must use HTTP or HTTPS");
        }
        if !url.username().is_empty()
            || url.password().is_some()
            || url.query().is_some()
            || url.fragment().is_some()
        {
            return Err("Do not put credentials, query parameters, or fragments in the API URL; use the API-key environment variable instead");
        }
        if url.scheme() == "http"
            && !matches!(url.host_str(), Some("localhost" | "127.0.0.1" | "::1"))
        {
            return Err("Use HTTPS for non-local API providers; plain HTTP is allowed only on this device");
        }
        if self.model.trim().is_empty() {
            return Err("Choose a model name before sending a message");
        }
        if !(5..=600).contains(&self.request_timeout_seconds) {
            return Err("Request timeout must be between 5 and 600 seconds");
        }
        Ok(())
    }
}

#[cfg(unix)]
fn set_private_file_permissions(path: &std::path::Path) -> Result<(), std::io::Error> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
}

#[cfg(not(unix))]
fn set_private_file_permissions(_path: &std::path::Path) -> Result<(), std::io::Error> {
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_valid_and_do_not_embed_a_secret() {
        let config = AppConfig::default();
        assert!(config.validate().is_ok());
        assert!(config.api_key().is_none());
        assert_eq!(config.api_key_env, "APEX_AI_API_KEY");
        assert_eq!(config.api_base_url, "http://127.0.0.1:11434/v1");
    }

    #[cfg(unix)]
    #[test]
    fn settings_file_permission_helper_sets_private_mode() {
        use std::os::unix::fs::PermissionsExt;
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("config.json");
        fs::write(&path, "{}").unwrap();
        set_private_file_permissions(&path).unwrap();
        assert_eq!(fs::metadata(path).unwrap().permissions().mode() & 0o777, 0o600);
    }

    #[test]
    fn rejects_credentials_and_query_parameters_in_provider_urls() {
        let mut config = AppConfig::default();
        config.api_base_url = "https://user:password@example.com/v1".into();
        assert!(config.validate().is_err());
        config.api_base_url = "https://example.com/v1?api_key=secret".into();
        assert!(config.validate().is_err());
        config.api_base_url = "https://example.com/v1".into();
        assert!(config.validate().is_ok());
    }

    #[test]
    fn rejects_invalid_urls_and_empty_models() {
        let mut config = AppConfig::default();
        config.api_base_url = "file:///tmp/key".into();
        assert!(config.validate().is_err());
        config.api_base_url = "http://example.com/v1".into();
        assert!(config.validate().is_err());
        config.api_base_url = "https://example.com/v1".into();
        config.model.clear();
        assert!(config.validate().is_err());
    }
}
