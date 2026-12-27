use std::collections::BTreeMap;
use std::fmt;
use std::io;

use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

pub(super) const PACK_MAGIC: &[u8; 4] = b"LD6P";
pub(super) const PACK_VERSION: u32 = 1;
pub(super) const PREFIX_SIZE: usize = 20;
pub(super) const INDEX_HEADER_SIZE: usize = 16;
pub(super) const WORD_RECORD_HEADER: usize = 8;
pub(super) const RESOURCE_RECORD_HEADER: usize = 24;
pub(super) const ENTRY_RECORD_SIZE: usize = 16;
pub(super) const BLOCK_RECORD_SIZE: usize = 16;

#[derive(Debug)]
pub enum PackError {
    Io(io::Error),
    Invalid(String),
    MissingSection(String),
}

impl fmt::Display for PackError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(error) => write!(formatter, "I/O error: {error}"),
            Self::Invalid(message) => write!(formatter, "invalid pack: {message}"),
            Self::MissingSection(name) => write!(formatter, "missing section: {name}"),
        }
    }
}

impl std::error::Error for PackError {}

impl From<io::Error> for PackError {
    fn from(error: io::Error) -> Self {
        Self::Io(error)
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct PackManifest {
    #[serde(rename = "format")]
    pub format_name: String,
    pub format_version: u32,
    pub pack_type: String,
    #[serde(default)]
    pub dictionary_id: String,
    #[serde(default)]
    pub entry_count: Option<u32>,
    #[serde(default)]
    pub word_count: Option<u32>,
    #[serde(default)]
    pub resource_count: Option<u32>,
    #[serde(default)]
    pub html_block_count: Option<u32>,
    pub sections: BTreeMap<String, (u64, u64)>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct SearchResult {
    pub normalized: String,
    pub headword: String,
    pub entry_id: u32,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ResourceInfo {
    pub path: String,
    pub mime: String,
    pub offset: u64,
    pub size: u64,
}

pub struct ResourceData<'a> {
    pub mime: String,
    pub bytes: &'a [u8],
}

pub fn normalize_headword(value: &str) -> String {
    let normalized: String = value.nfkc().collect::<String>().trim().to_string();
    let normalized = normalized
        .replace(['’', '‘'], "'")
        .replace(['“', '”'], "\"");
    normalized
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

pub fn normalize_resource_path(value: &str) -> String {
    let normalized: String = value.nfkc().collect();
    let replaced = normalized.trim().replace('\\', "/");
    let collapsed = replaced
        .split('/')
        .filter(|segment| !segment.is_empty())
        .collect::<Vec<_>>()
        .join("/");
    collapsed.to_lowercase()
}

pub(super) fn read_u16(data: &[u8], offset: usize) -> Result<u16, PackError> {
    let bytes: [u8; 2] = data
        .get(offset..offset + 2)
        .ok_or_else(|| PackError::Invalid("unexpected end of data".into()))?
        .try_into()
        .map_err(|_| PackError::Invalid("invalid u16".into()))?;
    Ok(u16::from_le_bytes(bytes))
}

pub(super) fn read_u32(data: &[u8], offset: usize) -> Result<u32, PackError> {
    let bytes: [u8; 4] = data
        .get(offset..offset + 4)
        .ok_or_else(|| PackError::Invalid("unexpected end of data".into()))?
        .try_into()
        .map_err(|_| PackError::Invalid("invalid u32".into()))?;
    Ok(u32::from_le_bytes(bytes))
}

pub(super) fn read_u64(data: &[u8], offset: usize) -> Result<u64, PackError> {
    let bytes: [u8; 8] = data
        .get(offset..offset + 8)
        .ok_or_else(|| PackError::Invalid("unexpected end of data".into()))?
        .try_into()
        .map_err(|_| PackError::Invalid("invalid u64".into()))?;
    Ok(u64::from_le_bytes(bytes))
}
