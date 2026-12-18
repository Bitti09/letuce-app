//! Persistent LoRA library records kept for imported backups and settings.

use lettuce_types::TimestampMillis;
use serde::{Deserialize, Serialize};

pub use crate::helpers::normalize_lora_keywords;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LoraKeywordSource {
    None,
    Metadata,
    Civitai,
    Manual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LoraArchitectureSource {
    None,
    Metadata,
    Civitai,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LoraCompatibility {
    Compatible,
    Incompatible,
    Unknown,
}

/// One library file's stored discovery, keyed by its library-relative path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoraRecord {
    pub path: String,
    pub filename: String,
    pub bytes_on_disk: u64,
    pub modified_at: u64,
    pub sha256: Option<String>,
    pub keywords: Vec<String>,
    pub keyword_source: LoraKeywordSource,
    pub architecture: Option<String>,
    pub architecture_source: LoraArchitectureSource,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum LoraLibraryRepositoryError {
    #[error("stored LoRA library data are invalid: {reason}")]
    InvalidData { reason: &'static str },
    #[error("LoRA library storage failed: {reason}")]
    Storage { reason: &'static str },
}

pub trait LoraLibraryRepository: Send + Sync {
    fn lora(&self, path: &str) -> Result<Option<LoraRecord>, LoraLibraryRepositoryError>;
    fn lora_by_filename(
        &self,
        filename: &str,
    ) -> Result<Option<LoraRecord>, LoraLibraryRepositoryError>;
    fn lora_file_by_sha256(
        &self,
        sha256: &str,
    ) -> Result<Option<LoraRecord>, LoraLibraryRepositoryError>;
    /// The newest other record of the same file content that found keywords
    /// or an architecture.
    fn lora_by_hash(&self, sha256: &str) -> Result<Option<LoraRecord>, LoraLibraryRepositoryError>;
    /// Records a file; a changed size or modification time forgets its hash,
    /// keywords and architecture.
    fn record_lora_file(
        &self,
        path: &str,
        filename: &str,
        bytes_on_disk: u64,
        modified_at: u64,
        now: TimestampMillis,
    ) -> Result<LoraRecord, LoraLibraryRepositoryError>;
    fn save_lora(
        &self,
        record: &LoraRecord,
        now: TimestampMillis,
    ) -> Result<(), LoraLibraryRepositoryError>;
    fn delete_lora(&self, path: &str) -> Result<(), LoraLibraryRepositoryError>;
    /// How many local image models list the LoRA in their settings.
    fn lora_model_references(&self, path: &str) -> Result<u64, LoraLibraryRepositoryError>;
}
