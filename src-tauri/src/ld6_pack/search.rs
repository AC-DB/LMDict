use super::format::{
    PackError, SearchResult, WORD_RECORD_HEADER, normalize_headword, read_u16, read_u32,
};
use super::reader::PackReader;

impl PackReader {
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
}
