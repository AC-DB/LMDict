use std::collections::{BTreeMap, HashMap, VecDeque};
use std::fmt;
use std::fs::File;
use std::io;
use std::path::Path;
use std::sync::{Arc, Mutex};

use memmap2::{Mmap, MmapOptions};
use serde::{Deserialize, Serialize};
use unicode_normalization::UnicodeNormalization;

const PACK_MAGIC: &[u8; 4] = b"LD6P";
const PACK_VERSION: u32 = 1;
const PREFIX_SIZE: usize = 20;
const INDEX_HEADER_SIZE: usize = 16;
const WORD_RECORD_HEADER: usize = 8;
const RESOURCE_RECORD_HEADER: usize = 24;
const ENTRY_RECORD_SIZE: usize = 16;
const BLOCK_RECORD_SIZE: usize = 16;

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

struct BlockCache {
    entries: HashMap<u32, Arc<Vec<u8>>>,
    order: VecDeque<u32>,
    capacity: usize,
}

impl BlockCache {
    fn new(capacity: usize) -> Self {
        Self {
            entries: HashMap::new(),
            order: VecDeque::new(),
            capacity: capacity.max(1),
        }
    }

    fn get(&mut self, block_id: u32) -> Option<Arc<Vec<u8>>> {
        let value = self.entries.get(&block_id).cloned()?;
        if let Some(position) = self.order.iter().position(|item| *item == block_id) {
            self.order.remove(position);
        }
        self.order.push_back(block_id);
        Some(value)
    }

    fn insert(&mut self, block_id: u32, value: Arc<Vec<u8>>) {
        self.entries.insert(block_id, value);
        if let Some(position) = self.order.iter().position(|item| *item == block_id) {
            self.order.remove(position);
        }
        self.order.push_back(block_id);
        while self.entries.len() > self.capacity {
            if let Some(oldest) = self.order.pop_front() {
                self.entries.remove(&oldest);
            }
        }
    }
}

pub struct PackReader {
    _file: File,
    mmap: Mmap,
    pub manifest: PackManifest,
    block_cache: Mutex<BlockCache>,
}

impl PackReader {
    pub fn open(path: impl AsRef<Path>) -> Result<Self, PackError> {
        Self::open_with_cache(path, 8)
    }

    pub fn open_with_cache(
        path: impl AsRef<Path>,
        block_cache_capacity: usize,
    ) -> Result<Self, PackError> {
        let file = File::open(path)?;
        // SAFETY: the file is opened read-only and the mapping is retained for
        // the complete lifetime of PackReader.
        let mmap = unsafe { MmapOptions::new().map(&file)? };
        if mmap.len() < PREFIX_SIZE {
            return Err(PackError::Invalid("file is shorter than prefix".into()));
        }
        if &mmap[0..4] != PACK_MAGIC {
            return Err(PackError::Invalid("bad magic".into()));
        }
        let version = read_u32(&mmap, 4)?;
        let manifest_length = read_u32(&mmap, 8)? as usize;
        let manifest_slot = read_u32(&mmap, 12)? as usize;
        let reserved = read_u32(&mmap, 16)?;
        if version != PACK_VERSION || reserved != 0 {
            return Err(PackError::Invalid("unsupported version or flags".into()));
        }
        if manifest_length > manifest_slot {
            return Err(PackError::Invalid("manifest exceeds slot".into()));
        }
        let manifest_end = PREFIX_SIZE
            .checked_add(manifest_length)
            .ok_or_else(|| PackError::Invalid("manifest length overflow".into()))?;
        let manifest_bytes = mmap
            .get(PREFIX_SIZE..manifest_end)
            .ok_or_else(|| PackError::Invalid("truncated manifest".into()))?;
        let manifest: PackManifest = serde_json::from_slice(manifest_bytes)
            .map_err(|error| PackError::Invalid(format!("manifest JSON: {error}")))?;
        if manifest.format_name != "LD6P" || manifest.format_version != PACK_VERSION {
            return Err(PackError::Invalid("manifest format mismatch".into()));
        }
        for (name, (offset, length)) in &manifest.sections {
            let offset = usize::try_from(*offset)
                .map_err(|_| PackError::Invalid(format!("offset too large: {name}")))?;
            let length = usize::try_from(*length)
                .map_err(|_| PackError::Invalid(format!("length too large: {name}")))?;
            let end = offset
                .checked_add(length)
                .ok_or_else(|| PackError::Invalid(format!("range overflow: {name}")))?;
            if end > mmap.len() {
                return Err(PackError::Invalid(format!("section outside file: {name}")));
            }
        }
        Ok(Self {
            _file: file,
            mmap,
            manifest,
            block_cache: Mutex::new(BlockCache::new(block_cache_capacity)),
        })
    }

    fn section(&self, name: &str) -> Result<&[u8], PackError> {
        let (offset, length) = self
            .manifest
            .sections
            .get(name)
            .copied()
            .ok_or_else(|| PackError::MissingSection(name.to_string()))?;
        let start = usize::try_from(offset)
            .map_err(|_| PackError::Invalid(format!("offset too large: {name}")))?;
        let length = usize::try_from(length)
            .map_err(|_| PackError::Invalid(format!("length too large: {name}")))?;
        self.mmap
            .get(start..start + length)
            .ok_or_else(|| PackError::Invalid(format!("section outside file: {name}")))
    }

    fn index_view<'a>(
        &'a self,
        section_name: &str,
        expected_magic: &[u8; 4],
    ) -> Result<(usize, usize, &'a [u8]), PackError> {
        let section = self.section(section_name)?;
        if section.len() < INDEX_HEADER_SIZE || &section[0..4] != expected_magic {
            return Err(PackError::Invalid(format!(
                "bad index header: {section_name}"
            )));
        }
        let version = read_u32(section, 4)?;
        let count = read_u32(section, 8)? as usize;
        let data_start = read_u32(section, 12)? as usize;
        if version != PACK_VERSION {
            return Err(PackError::Invalid(format!(
                "bad index version: {section_name}"
            )));
        }
        let offsets_end = INDEX_HEADER_SIZE + (count + 1) * 4;
        if data_start < offsets_end || data_start > section.len() {
            return Err(PackError::Invalid(format!(
                "bad index data offset: {section_name}"
            )));
        }
        Ok((count, data_start, section))
    }

    fn index_record_position(
        section: &[u8],
        data_start: usize,
        index: usize,
    ) -> Result<usize, PackError> {
        let offset_position = INDEX_HEADER_SIZE
            .checked_add(index * 4)
            .ok_or_else(|| PackError::Invalid("index position overflow".into()))?;
        let relative = read_u32(section, offset_position)? as usize;
        let position = data_start
            .checked_add(relative)
            .ok_or_else(|| PackError::Invalid("record position overflow".into()))?;
        if position >= section.len() {
            return Err(PackError::Invalid("record outside index".into()));
        }
        Ok(position)
    }

    fn word_at(&self, index: usize) -> Result<(&str, &str, u32), PackError> {
        let (count, data_start, section) = self.index_view("word_index", b"WIDX")?;
        if index >= count {
            return Err(PackError::Invalid("word index out of bounds".into()));
        }
        let position = Self::index_record_position(section, data_start, index)?;
        let normalized_len = read_u16(section, position)? as usize;
        let original_len = read_u16(section, position + 2)? as usize;
        let entry_id = read_u32(section, position + 4)?;
        let text_start = position + WORD_RECORD_HEADER;
        let original_start = text_start + normalized_len;
        let record_end = original_start + original_len;
        let normalized = std::str::from_utf8(
            section
                .get(text_start..original_start)
                .ok_or_else(|| PackError::Invalid("truncated word index".into()))?,
        )
        .map_err(|error| PackError::Invalid(format!("word UTF-8: {error}")))?;
        let original = std::str::from_utf8(
            section
                .get(original_start..record_end)
                .ok_or_else(|| PackError::Invalid("truncated word index".into()))?,
        )
        .map_err(|error| PackError::Invalid(format!("word UTF-8: {error}")))?;
        Ok((normalized, original, entry_id))
    }

    pub fn word_count(&self) -> Result<usize, PackError> {
        Ok(self.index_view("word_index", b"WIDX")?.0)
    }

    fn lower_bound(&self, query: &str) -> Result<usize, PackError> {
        let mut low = 0;
        let mut high = self.word_count()?;
        while low < high {
            let middle = low + (high - low) / 2;
            if self.word_at(middle)?.0 < query {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        Ok(low)
    }

    pub fn lookup_exact(&self, query: &str) -> Result<Vec<SearchResult>, PackError> {
        let normalized = normalize_headword(query);
        let count = self.word_count()?;
        let mut index = self.lower_bound(&normalized)?;
        let mut results = Vec::new();
        while index < count {
            let (key, original, entry_id) = self.word_at(index)?;
            if key != normalized {
                break;
            }
            results.push(SearchResult {
                normalized: key.to_string(),
                headword: original.to_string(),
                entry_id,
            });
            index += 1;
        }
        Ok(results)
    }

    pub fn lookup_prefix(&self, query: &str, limit: usize) -> Result<Vec<SearchResult>, PackError> {
        let normalized = normalize_headword(query);
        if normalized.is_empty() || limit == 0 {
            return Ok(Vec::new());
        }
        let count = self.word_count()?;
        let mut index = self.lower_bound(&normalized)?;
        let mut results = Vec::new();
        while index < count && results.len() < limit {
            let (key, original, entry_id) = self.word_at(index)?;
            if !key.starts_with(&normalized) {
                break;
            }
            results.push(SearchResult {
                normalized: key.to_string(),
                headword: original.to_string(),
                entry_id,
            });
            index += 1;
        }
        Ok(results)
    }

    pub fn get_entry_html(&self, entry_id: u32) -> Result<String, PackError> {
        let entry_directory = self.section("entry_directory")?;
        let position = (entry_id as usize)
            .checked_mul(ENTRY_RECORD_SIZE)
            .ok_or_else(|| PackError::Invalid("entry id overflow".into()))?;
        if position + ENTRY_RECORD_SIZE > entry_directory.len() {
            return Err(PackError::Invalid("entry id out of bounds".into()));
        }
        let block_id = read_u32(entry_directory, position)?;
        let inner_offset = read_u32(entry_directory, position + 4)? as usize;
        let byte_length = read_u32(entry_directory, position + 8)? as usize;
        let flags = read_u32(entry_directory, position + 12)?;
        if flags != 0 {
            return Err(PackError::Invalid("unsupported entry flags".into()));
        }
        let block = self.get_block(block_id)?;
        let end = inner_offset
            .checked_add(byte_length)
            .ok_or_else(|| PackError::Invalid("entry range overflow".into()))?;
        let bytes = block
            .get(inner_offset..end)
            .ok_or_else(|| PackError::Invalid("entry outside HTML block".into()))?;
        String::from_utf8(bytes.to_vec())
            .map_err(|error| PackError::Invalid(format!("entry UTF-8: {error}")))
    }

    fn get_block(&self, block_id: u32) -> Result<Arc<Vec<u8>>, PackError> {
        {
            let mut cache = self
                .block_cache
                .lock()
                .map_err(|_| PackError::Invalid("block cache lock poisoned".into()))?;
            if let Some(value) = cache.get(block_id) {
                return Ok(value);
            }
        }

        let directory = self.section("html_block_directory")?;
        let position = (block_id as usize)
            .checked_mul(BLOCK_RECORD_SIZE)
            .ok_or_else(|| PackError::Invalid("block id overflow".into()))?;
        if position + BLOCK_RECORD_SIZE > directory.len() {
            return Err(PackError::Invalid("block id out of bounds".into()));
        }
        let compressed_offset = read_u64(directory, position)? as usize;
        let compressed_length = read_u32(directory, position + 8)? as usize;
        let uncompressed_length = read_u32(directory, position + 12)? as usize;
        let blocks = self.section("html_blocks_zstd")?;
        let end = compressed_offset
            .checked_add(compressed_length)
            .ok_or_else(|| PackError::Invalid("block range overflow".into()))?;
        let compressed = blocks
            .get(compressed_offset..end)
            .ok_or_else(|| PackError::Invalid("block outside HTML section".into()))?;
        let decompressed = zstd::bulk::decompress(compressed, uncompressed_length)
            .map_err(|error| PackError::Invalid(format!("zstd decompress: {error}")))?;
        if decompressed.len() != uncompressed_length {
            return Err(PackError::Invalid("HTML block size mismatch".into()));
        }
        let block = Arc::new(decompressed);
        let mut cache = self
            .block_cache
            .lock()
            .map_err(|_| PackError::Invalid("block cache lock poisoned".into()))?;
        cache.insert(block_id, Arc::clone(&block));
        Ok(block)
    }

    fn resource_at(&self, index: usize) -> Result<ResourceInfo, PackError> {
        let (count, data_start, section) = self.index_view("resource_index", b"RIDX")?;
        if index >= count {
            return Err(PackError::Invalid("resource index out of bounds".into()));
        }
        let position = Self::index_record_position(section, data_start, index)?;
        let path_length = read_u32(section, position)? as usize;
        let mime_length = read_u32(section, position + 4)? as usize;
        let offset = read_u64(section, position + 8)?;
        let size = read_u64(section, position + 16)?;
        let text_start = position + RESOURCE_RECORD_HEADER;
        let mime_start = text_start + path_length;
        let record_end = mime_start + mime_length;
        let path = std::str::from_utf8(
            section
                .get(text_start..mime_start)
                .ok_or_else(|| PackError::Invalid("truncated resource index".into()))?,
        )
        .map_err(|error| PackError::Invalid(format!("resource UTF-8: {error}")))?;
        let mime = std::str::from_utf8(
            section
                .get(mime_start..record_end)
                .ok_or_else(|| PackError::Invalid("truncated resource index".into()))?,
        )
        .map_err(|error| PackError::Invalid(format!("MIME UTF-8: {error}")))?;
        Ok(ResourceInfo {
            path: path.to_string(),
            mime: mime.to_string(),
            offset,
            size,
        })
    }

    pub fn resource_count(&self) -> Result<usize, PackError> {
        Ok(self.index_view("resource_index", b"RIDX")?.0)
    }

    pub fn resource_info(&self, index: usize) -> Result<ResourceInfo, PackError> {
        self.resource_at(index)
    }

    pub fn lookup_resource(&self, path: &str) -> Result<Option<ResourceInfo>, PackError> {
        let normalized = normalize_resource_path(path);
        let count = self.resource_count()?;
        let mut low = 0;
        let mut high = count;
        while low < high {
            let middle = low + (high - low) / 2;
            if self.resource_at(middle)?.path < normalized {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        if low >= count {
            return Ok(None);
        }
        let info = self.resource_at(low)?;
        if info.path != normalized {
            return Ok(None);
        }
        Ok(Some(info))
    }

    pub fn get_resource(&self, path: &str) -> Result<Option<ResourceData<'_>>, PackError> {
        let Some(info) = self.lookup_resource(path)? else {
            return Ok(None);
        };
        let blobs = self.section("resource_blobs")?;
        let offset = usize::try_from(info.offset)
            .map_err(|_| PackError::Invalid("resource offset too large".into()))?;
        let size = usize::try_from(info.size)
            .map_err(|_| PackError::Invalid("resource size too large".into()))?;
        let end = offset
            .checked_add(size)
            .ok_or_else(|| PackError::Invalid("resource range overflow".into()))?;
        let bytes = blobs
            .get(offset..end)
            .ok_or_else(|| PackError::Invalid("resource outside blob section".into()))?;
        Ok(Some(ResourceData {
            mime: info.mime,
            bytes,
        }))
    }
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

fn read_u16(data: &[u8], offset: usize) -> Result<u16, PackError> {
    let bytes: [u8; 2] = data
        .get(offset..offset + 2)
        .ok_or_else(|| PackError::Invalid("unexpected end of data".into()))?
        .try_into()
        .map_err(|_| PackError::Invalid("invalid u16".into()))?;
    Ok(u16::from_le_bytes(bytes))
}

fn read_u32(data: &[u8], offset: usize) -> Result<u32, PackError> {
    let bytes: [u8; 4] = data
        .get(offset..offset + 4)
        .ok_or_else(|| PackError::Invalid("unexpected end of data".into()))?
        .try_into()
        .map_err(|_| PackError::Invalid("invalid u32".into()))?;
    Ok(u32::from_le_bytes(bytes))
}

fn read_u64(data: &[u8], offset: usize) -> Result<u64, PackError> {
    let bytes: [u8; 8] = data
        .get(offset..offset + 8)
        .ok_or_else(|| PackError::Invalid("unexpected end of data".into()))?
        .try_into()
        .map_err(|_| PackError::Invalid("invalid u64".into()))?;
    Ok(u64::from_le_bytes(bytes))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn base_pack_path() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("resources")
            .join("longman6-base.ldpack")
    }

    #[test]
    fn normalization_matches_builder_rules() {
        assert_eq!(normalize_headword("  Don’t   STOP! "), "don't stop!");
        assert_eq!(
            normalize_resource_path(r"\IMG\Abacus.JPG"),
            "img/abacus.jpg"
        );
    }

    #[test]
    fn full_base_pack_meets_contract() {
        let path = base_pack_path();
        if !path.is_file() {
            eprintln!("skipping full pack test: {}", path.display());
            return;
        }
        let reader = PackReader::open(path).expect("open base pack");
        assert_eq!(reader.manifest.pack_type, "base");
        assert_eq!(reader.manifest.entry_count, Some(74_353));
        assert_eq!(reader.manifest.word_count, Some(74_353));
        assert_eq!(reader.manifest.resource_count, Some(1_084));
        assert_eq!(reader.manifest.html_block_count, Some(1_519));

        let exact = reader.lookup_exact("pronunciation").expect("exact lookup");
        assert_eq!(exact.len(), 1);
        assert_eq!(exact[0].headword, "pronunciation");
        assert_eq!(exact[0].entry_id, 50_920);

        let prefix = reader.lookup_prefix("pronun", 10).expect("prefix lookup");
        assert!(!prefix.is_empty());
        assert!(prefix.iter().any(|item| item.headword == "pronunciation"));

        let html = reader.get_entry_html(50_920).expect("read entry html");
        assert_eq!(html.chars().count(), 8_177);
        assert!(html.contains("https://dict.localhost/"));

        let cover = reader
            .get_resource("cover.jpg")
            .expect("lookup cover")
            .expect("cover exists");
        assert_eq!(cover.mime, "image/jpeg");
        assert_eq!(cover.bytes.len(), 103_896);

        let css = reader
            .get_resource("lm6.css")
            .expect("lookup css")
            .expect("css exists");
        assert_eq!(css.mime, "text/css; charset=utf-8");
        assert_eq!(css.bytes.len(), 9_757);

        assert!(
            reader
                .lookup_resource("does/not/exist.mp3")
                .expect("missing resource lookup")
                .is_none()
        );
    }
}
