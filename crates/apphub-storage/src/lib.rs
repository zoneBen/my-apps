//! Storage abstraction and local filesystem implementation.
//!
//! Only server-generated storage keys are accepted. Keys are validated so no
//! user-controlled path can escape the configured storage root.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum StorageError {
    #[error("storage io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid storage key: {0}")]
    InvalidKey(String),
    #[error("storage object not found: {0}")]
    NotFound(String),
    #[error("unsupported storage driver: {0}")]
    Unsupported(String),
}

#[async_trait]
pub trait Storage: Send + Sync {
    /// Verify that the storage backend is usable (directories exist/writable).
    async fn health_check(&self) -> Result<(), StorageError>;

    /// Write an object under a validated storage key.
    async fn put(&self, key: &str, data: &[u8]) -> Result<(), StorageError>;

    /// Read an object's full contents.
    async fn get(&self, key: &str) -> Result<Vec<u8>, StorageError>;

    /// Delete an object. Deleting a missing key succeeds.
    async fn delete(&self, key: &str) -> Result<(), StorageError>;
}

#[derive(Debug, Clone)]
pub struct LocalStorage {
    root: PathBuf,
}

impl LocalStorage {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn files_dir(&self) -> PathBuf {
        self.root.join("files")
    }

    pub fn uploads_tmp_dir(&self) -> PathBuf {
        self.root.join("uploads").join("tmp")
    }

    /// Create the directory layout used by uploads and objects.
    pub async fn ensure_dirs(&self) -> Result<(), StorageError> {
        tokio::fs::create_dir_all(self.files_dir()).await?;
        tokio::fs::create_dir_all(self.uploads_tmp_dir()).await?;
        Ok(())
    }

    /// Resolve a storage key inside the root, rejecting unsafe inputs.
    pub fn resolve_key(&self, key: &str) -> Result<PathBuf, StorageError> {
        if key.is_empty() || key.len() > 512 {
            return Err(StorageError::InvalidKey(key.to_owned()));
        }
        if key.starts_with('/') || key.contains('\\') {
            return Err(StorageError::InvalidKey(key.to_owned()));
        }

        let mut resolved = self.root.clone();
        for segment in key.split('/') {
            if segment.is_empty()
                || segment == "."
                || segment == ".."
                || !segment
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
            {
                return Err(StorageError::InvalidKey(key.to_owned()));
            }
            resolved.push(segment);
        }

        if !resolved.starts_with(&self.root) {
            return Err(StorageError::InvalidKey(key.to_owned()));
        }

        Ok(resolved)
    }
}

#[async_trait]
impl Storage for LocalStorage {
    async fn health_check(&self) -> Result<(), StorageError> {
        self.ensure_dirs().await?;
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let probe = self
            .root
            .join(format!(".healthcheck-{}-{nanos}", std::process::id()));
        tokio::fs::write(&probe, b"ok").await?;
        tokio::fs::remove_file(&probe).await?;
        Ok(())
    }

    async fn put(&self, key: &str, data: &[u8]) -> Result<(), StorageError> {
        let path = self.resolve_key(key)?;
        if let Some(parent) = path.parent() {
            tokio::fs::create_dir_all(parent).await?;
        }
        tokio::fs::write(&path, data).await?;
        Ok(())
    }

    async fn get(&self, key: &str) -> Result<Vec<u8>, StorageError> {
        let path = self.resolve_key(key)?;
        match tokio::fs::read(&path).await {
            Ok(data) => Ok(data),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                Err(StorageError::NotFound(key.to_owned()))
            }
            Err(err) => Err(err.into()),
        }
    }

    async fn delete(&self, key: &str) -> Result<(), StorageError> {
        let path = self.resolve_key(key)?;
        match tokio::fs::remove_file(&path).await {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(err) => Err(err.into()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn local_storage_round_trip() {
        let dir = tempfile::tempdir().expect("tempdir");
        let storage = LocalStorage::new(dir.path());
        storage.health_check().await.expect("health check");

        storage
            .put("files/ab/cd/object-1", b"hello")
            .await
            .expect("put");
        assert_eq!(
            storage.get("files/ab/cd/object-1").await.expect("get"),
            b"hello"
        );
        storage
            .delete("files/ab/cd/object-1")
            .await
            .expect("delete");
        assert!(matches!(
            storage.get("files/ab/cd/object-1").await,
            Err(StorageError::NotFound(_))
        ));
        // Deleting a missing key is idempotent.
        storage
            .delete("files/ab/cd/object-1")
            .await
            .expect("delete missing");
    }

    #[test]
    fn rejects_path_traversal_and_absolute_keys() {
        let storage = LocalStorage::new("data-root");
        for bad in [
            "",
            "/etc/passwd",
            "../secret",
            "files/../../secret",
            "files\\windows",
            "files/a b",
            "./files/x",
            "files//x",
        ] {
            assert!(
                storage.resolve_key(bad).is_err(),
                "should reject key: {bad:?}"
            );
        }
        assert!(storage.resolve_key("files/ab/cd/object-1").is_ok());
    }
}
