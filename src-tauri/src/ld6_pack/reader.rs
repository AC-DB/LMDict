use std::fs::File;
use std::path::Path;
use std::sync::Mutex;

use memmap2::{Mmap, MmapOptions};

use super::cache::BlockCache;
use super::format::{
    INDEX_HEADER_SIZE, PACK_MAGIC, PACK_VERSION, PREFIX_SIZE, PackError, PackManifest, read_u32,
};

pub struct PackReader {
    _file: File,
    pub(super) mmap: Mmap,
    pub manifest: PackManifest,
    pub(super) block_cache: Mutex<BlockCache>,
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

    pub(super) fn section(&self, name: &str) -> Result<&[u8], PackError> {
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

    pub(super) fn index_view<'a>(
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

    pub(super) fn index_record_position(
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
}
