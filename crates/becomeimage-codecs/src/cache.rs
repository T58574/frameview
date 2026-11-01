use redb::{CommitError, Database, TableDefinition};
use std::path::Path;
use std::sync::Arc;
use thiserror::Error;

const THUMBNAIL_TABLE: TableDefinition<&str, &[u8]> = TableDefinition::new("thumbnails_v2");

#[derive(Debug, Error)]
pub enum CacheError {
    #[error("Database error: {0}")]
    Database(#[from] redb::DatabaseError),
    #[error("Transaction error: {0}")]
    Transaction(#[from] Box<redb::TransactionError>),
    #[error("Commit error: {0}")]
    Commit(#[from] CommitError),
    #[error("Table error: {0}")]
    Table(#[from] redb::TableError),
    #[error("Storage error: {0}")]
    Storage(#[from] redb::StorageError),
    #[error("Serialization error")]
    Serialization,
}

impl From<redb::TransactionError> for CacheError {
    fn from(err: redb::TransactionError) -> Self {
        Self::Transaction(Box::new(err))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ThumbnailRecord {
    pub width: u32,
    pub height: u32,
    pub orig_width: u32,
    pub orig_height: u32,
    pub rgba8: Vec<u8>,
}

impl ThumbnailRecord {
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(16 + self.rgba8.len());
        bytes.extend_from_slice(&self.width.to_le_bytes());
        bytes.extend_from_slice(&self.height.to_le_bytes());
        bytes.extend_from_slice(&self.orig_width.to_le_bytes());
        bytes.extend_from_slice(&self.orig_height.to_le_bytes());
        bytes.extend_from_slice(&self.rgba8);
        bytes
    }

    pub fn from_bytes(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < 16 {
            return None;
        }
        let width = u32::from_le_bytes(bytes[0..4].try_into().ok()?);
        let height = u32::from_le_bytes(bytes[4..8].try_into().ok()?);
        let orig_width = u32::from_le_bytes(bytes[8..12].try_into().ok()?);
        let orig_height = u32::from_le_bytes(bytes[12..16].try_into().ok()?);
        let rgba8 = bytes[16..].to_vec();

        // Strict validation: payload length MUST match width * height * 4
        let expected_len = (width as usize).checked_mul(height as usize)?.checked_mul(4)?;
        if rgba8.len() != expected_len {
            tracing::warn!(
                "Mismatched thumbnail record: expected {expected_len} bytes for {width}x{height}, found {}",
                rgba8.len()
            );
            return None;
        }

        Some(Self {
            width,
            height,
            orig_width,
            orig_height,
            rgba8,
        })
    }
}

pub struct ThumbnailCache {
    db: Arc<Database>,
}

impl ThumbnailCache {
    pub fn open<P: AsRef<Path>>(path: P) -> Result<Self, CacheError> {
        let db = Database::create(path)?;
        // Ensure table exists
        let write_txn = db.begin_write()?;
        {
            let _ = write_txn.open_table(THUMBNAIL_TABLE)?;
        }
        write_txn.commit()?;
        Ok(Self { db: Arc::new(db) })
    }

    fn make_key(path: &Path, modified_timestamp_secs: u64, target_size: u32) -> String {
        format!("{}:{}:{}", path.to_string_lossy(), modified_timestamp_secs, target_size)
    }

    pub fn get(&self, path: &Path, modified_timestamp_secs: u64, target_size: u32) -> Option<ThumbnailRecord> {
        let key = Self::make_key(path, modified_timestamp_secs, target_size);
        let read_txn = self.db.begin_read().ok()?;
        let table = read_txn.open_table(THUMBNAIL_TABLE).ok()?;
        let value = table.get(key.as_str()).ok()??;
        ThumbnailRecord::from_bytes(value.value())
    }

    pub fn insert(
        &self,
        path: &Path,
        modified_timestamp_secs: u64,
        target_size: u32,
        record: &ThumbnailRecord,
    ) -> Result<(), CacheError> {
        let key = Self::make_key(path, modified_timestamp_secs, target_size);
        let bytes = record.to_bytes();
        let write_txn = self.db.begin_write()?;
        {
            let mut table = write_txn.open_table(THUMBNAIL_TABLE)?;
            table.insert(key.as_str(), bytes.as_slice())?;
        }
        write_txn.commit()?;
        Ok(())
    }

    pub fn remove(&self, path: &Path, modified_timestamp_secs: u64, target_size: u32) -> Result<(), CacheError> {
        let key = Self::make_key(path, modified_timestamp_secs, target_size);
        let write_txn = self.db.begin_write()?;
        {
            let mut table = write_txn.open_table(THUMBNAIL_TABLE)?;
            table.remove(key.as_str())?;
        }
        write_txn.commit()?;
        Ok(())
    }
}
