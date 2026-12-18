//! Storage abstraction and local filesystem implementation.
//!
//! Only server-generated storage keys are accepted. Keys are validated so no
//! user-controlled path can escape the configured storage root.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use async_trait::async_trait;
use sha2::{Digest, Sha256};
use thiserror::Error;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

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
    #[error("upload chunk missing: {0}")]
    MissingChunk(i64),
    #[error("checksum mismatch: {0}")]
    ChecksumMismatch(String),
}

/// Result of assembling a chunked upload into a final stored object.
#[derive(Debug, Clone)]
pub struct AssembledObject {
    pub storage_key: String,
    pub size_bytes: u64,
    pub sha256: String,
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

    fn upload_dir(&self, upload_id: &str) -> Result<PathBuf, StorageError> {
        validate_segment(upload_id)?;
        Ok(self.uploads_tmp_dir().join(upload_id))
    }

    /// Write a single upload chunk to the temporary upload directory.
    pub async fn write_chunk(
        &self,
        upload_id: &str,
        index: i64,
        data: &[u8],
    ) -> Result<(), StorageError> {
        if index < 0 {
            return Err(StorageError::InvalidKey(index.to_string()));
        }
        let dir = self.upload_dir(upload_id)?;
        tokio::fs::create_dir_all(&dir).await?;
        tokio::fs::write(dir.join(format!("{index}.part")), data).await?;
        Ok(())
    }

    /// List chunk indices currently present on disk for an upload session.
    pub async fn uploaded_chunks(&self, upload_id: &str) -> Result<Vec<i64>, StorageError> {
        let dir = self.upload_dir(upload_id)?;
        let mut entries = match tokio::fs::read_dir(&dir).await {
            Ok(entries) => entries,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(err) => return Err(err.into()),
        };
        let mut chunks = Vec::new();
        while let Some(entry) = entries.next_entry().await? {
            let name = entry.file_name();
            let Some(name) = name.to_str() else {
                continue;
            };
            let Some(number) = name.strip_suffix(".part") else {
                continue;
            };
            if let Ok(index) = number.parse::<i64>() {
                if index >= 0 {
                    chunks.push(index);
                }
            }
        }
        chunks.sort_unstable();
        Ok(chunks)
    }

    /// Assemble all chunks into a final stored object, verifying size and SHA-256.
    ///
    /// On checksum/size mismatch the temporary assembled file is removed and the
    /// chunks are kept so the caller can retry after re-uploading bad chunks.
    pub async fn finalize_upload(
        &self,
        upload_id: &str,
        total_chunks: i64,
        expected_size: u64,
        expected_sha256: &str,
        file_id: &str,
    ) -> Result<AssembledObject, StorageError> {
        if total_chunks <= 0 {
            return Err(StorageError::InvalidKey(upload_id.to_owned()));
        }
        validate_segment(file_id)?;
        if file_id.len() < 4 {
            return Err(StorageError::InvalidKey(file_id.to_owned()));
        }
        let dir = self.upload_dir(upload_id)?;
        let temp_path = dir.join("assemble.tmp");

        let result = async {
            let mut output = tokio::fs::File::create(&temp_path).await?;
            let mut hasher = Sha256::new();
            let mut total_size: u64 = 0;
            let mut buffer = vec![0u8; 64 * 1024];

            for index in 0..total_chunks {
                let chunk_path = dir.join(format!("{index}.part"));
                let mut chunk = match tokio::fs::File::open(&chunk_path).await {
                    Ok(file) => file,
                    Err(err) if err.kind() == std::io::ErrorKind::NotFound => {
                        return Err(StorageError::MissingChunk(index));
                    }
                    Err(err) => return Err(err.into()),
                };
                loop {
                    let read = chunk.read(&mut buffer).await?;
                    if read == 0 {
                        break;
                    }
                    output.write_all(&buffer[..read]).await?;
                    hasher.update(&buffer[..read]);
                    total_size += read as u64;
                }
            }
            output.flush().await?;
            drop(output);

            let sha256 = format!("{:x}", hasher.finalize());
            if total_size != expected_size || !sha256.eq_ignore_ascii_case(expected_sha256) {
                let _ = tokio::fs::remove_file(&temp_path).await;
                return Err(StorageError::ChecksumMismatch(format!(
                    "expected size {expected_size} sha256 {expected_sha256}, \
                     got size {total_size} sha256 {sha256}"
                )));
            }

            let storage_key = format!("files/{}/{}/{}", &file_id[..2], &file_id[2..4], file_id);
            let final_path = self.resolve_key(&storage_key)?;
            if let Some(parent) = final_path.parent() {
                tokio::fs::create_dir_all(parent).await?;
            }
            tokio::fs::rename(&temp_path, &final_path).await?;

            Ok(AssembledObject {
                storage_key,
                size_bytes: total_size,
                sha256,
            })
        }
        .await;

        if result.is_err() {
            let _ = tokio::fs::remove_file(&temp_path).await;
        }
        result
    }

    /// Remove all temporary chunks for an upload session.
    pub async fn remove_upload_dir(&self, upload_id: &str) -> Result<(), StorageError> {
        let dir = self.upload_dir(upload_id)?;
        match tokio::fs::remove_dir_all(&dir).await {
            Ok(()) => Ok(()),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(err) => Err(err.into()),
        }
    }

    /// Resolve the filesystem path for an existing storage key.
    pub fn object_path(&self, key: &str) -> Result<PathBuf, StorageError> {
        self.resolve_key(key)
    }
}

fn validate_segment(segment: &str) -> Result<(), StorageError> {
    if segment.is_empty()
        || segment.len() > 128
        || segment == "."
        || segment == ".."
        || !segment
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    {
        return Err(StorageError::InvalidKey(segment.to_owned()));
    }
    Ok(())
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

    #[tokio::test]
    async fn assembles_chunks_and_verifies_checksum() {
        let dir = tempfile::tempdir().expect("tempdir");
        let storage = LocalStorage::new(dir.path());
        let upload_id = "upload-1";
        let file_id = "0193b8f0-aaaa-bbbb-cccc-000000000001";
        let part1 = b"hello ";
        let part2 = b"world";
        let full = b"hello world";
        let expected_sha = {
            use sha2::{Digest, Sha256};
            format!("{:x}", Sha256::digest(full))
        };

        storage
            .write_chunk(upload_id, 0, part1)
            .await
            .expect("chunk 0");
        storage
            .write_chunk(upload_id, 1, part2)
            .await
            .expect("chunk 1");
        assert_eq!(
            storage.uploaded_chunks(upload_id).await.expect("chunks"),
            vec![0, 1]
        );

        let assembled = storage
            .finalize_upload(upload_id, 2, full.len() as u64, &expected_sha, file_id)
            .await
            .expect("finalize");
        assert_eq!(assembled.storage_key, format!("files/01/93/{file_id}"));
        assert_eq!(
            storage.get(&assembled.storage_key).await.expect("get"),
            full
        );

        // Checksum mismatch keeps chunks so the client can retry.
        let upload2 = "upload-2";
        storage
            .write_chunk(upload2, 0, b"abc")
            .await
            .expect("chunk");
        let err = storage
            .finalize_upload(upload2, 1, 3, &"0".repeat(64), "abcdef-1234")
            .await
            .expect_err("checksum mismatch");
        assert!(matches!(err, StorageError::ChecksumMismatch(_)));
        assert_eq!(
            storage.uploaded_chunks(upload2).await.expect("chunks"),
            vec![0]
        );

        storage.remove_upload_dir(upload2).await.expect("cleanup");
        assert!(storage
            .uploaded_chunks(upload2)
            .await
            .expect("chunks")
            .is_empty());
    }
}
