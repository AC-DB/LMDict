use std::sync::Arc;

use super::format::{BLOCK_RECORD_SIZE, ENTRY_RECORD_SIZE, PackError, read_u32, read_u64};
use super::reader::PackReader;

impl PackReader {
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
}
