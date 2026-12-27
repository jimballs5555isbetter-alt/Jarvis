use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf};
use thiserror::Error;

use crate::provider::ChatMessage;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Conversation {
    pub id: String,
    pub title: String,
    pub updated_unix: u64,
    pub messages: Vec<ChatMessage>,
}

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("Could not locate the user data directory")]
    NoDataDirectory,
    #[error("Could not read or write conversation history: {0}")]
    Io(#[from] std::io::Error),
    #[error("Conversation history is invalid: {0}")]
    Json(#[from] serde_json::Error),
}

#[derive(Debug, Clone)]
pub struct ConversationStore {
    path: PathBuf,
}

impl ConversationStore {
    pub fn new(path: PathBuf) -> Self { Self { path } }

    pub fn default_path() -> Result<PathBuf, StorageError> {
        let root = dirs::data_local_dir().ok_or(StorageError::NoDataDirectory)?;
        Ok(root.join("apex-ai").join("conversations.json"))
    }

    pub fn load(&self) -> Result<Vec<Conversation>, StorageError> {
        if !self.path.exists() { return Ok(Vec::new()); }
        let data = fs::read_to_string(&self.path)?;
        Ok(serde_json::from_str(&data)?)
    }

    pub fn save(&self, conversations: &[Conversation]) -> Result<(), StorageError> {
        let parent = self.path.parent().ok_or(StorageError::NoDataDirectory)?;
        fs::create_dir_all(parent)?;
        let data = serde_json::to_vec_pretty(conversations)?;
        let temporary = self.path.with_extension("json.tmp");
        fs::write(&temporary, data)?;
        set_private_file_permissions(&temporary)?;
        fs::rename(temporary, &self.path)?;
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
    use tempfile::tempdir;

    #[test]
    fn saves_and_reloads_conversations() {
        let directory = tempdir().unwrap();
        let store = ConversationStore::new(directory.path().join("history.json"));
        let expected = vec![Conversation {
            id: "test-1".into(),
            title: "Hello".into(),
            updated_unix: 123,
            messages: vec![ChatMessage::user("hello"), ChatMessage::assistant("world")],
        }];
        store.save(&expected).unwrap();
        assert_eq!(store.load().unwrap(), expected);
    }

    #[test]
    fn malformed_history_is_reported_without_changing_the_file() {
        let directory = tempdir().unwrap();
        let path = directory.path().join("history.json");
        fs::write(&path, "{not valid json").unwrap();
        let store = ConversationStore::new(path.clone());
        assert!(store.load().is_err());
        assert_eq!(fs::read_to_string(path).unwrap(), "{not valid json");
    }

    #[cfg(unix)]
    #[test]
    fn history_file_is_private_to_the_current_user() {
        use std::os::unix::fs::PermissionsExt;
        let directory = tempdir().unwrap();
        let path = directory.path().join("history.json");
        let store = ConversationStore::new(path.clone());
        store.save(&[]).unwrap();
        assert_eq!(fs::metadata(path).unwrap().permissions().mode() & 0o777, 0o600);
    }

    #[test]
    fn missing_history_is_an_empty_list() {
        let directory = tempdir().unwrap();
        let store = ConversationStore::new(directory.path().join("missing.json"));
        assert!(store.load().unwrap().is_empty());
    }
}
