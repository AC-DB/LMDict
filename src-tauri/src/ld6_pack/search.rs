use super::format::{
    PackError, SearchResult, WORD_RECORD_HEADER, normalize_headword, read_u16, read_u32,
};
use super::reader::PackReader;

pub struct LookupResults {
    pub exact: Vec<SearchResult>,
    pub prefix: Vec<SearchResult>,
}

impl PackReader {
    fn word_at(
        section: &[u8],
        data_start: usize,
        index: usize,
    ) -> Result<(&str, &str, u32), PackError> {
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

    fn lower_bound(
        section: &[u8],
        data_start: usize,
        count: usize,
        query: &str,
    ) -> Result<usize, PackError> {
        let mut low = 0;
        let mut high = count;
        while low < high {
            let middle = low + (high - low) / 2;
            if Self::word_at(section, data_start, middle)?.0 < query {
                low = middle + 1;
            } else {
                high = middle;
            }
        }
        Ok(low)
    }

    pub fn lookup(&self, query: &str, limit: usize) -> Result<LookupResults, PackError> {
        let normalized = normalize_headword(query);
        if normalized.is_empty() {
            return Ok(LookupResults {
                exact: Vec::new(),
                prefix: Vec::new(),
            });
        }

        let (count, data_start, section) = self.index_view("word_index", b"WIDX")?;
        let mut index = Self::lower_bound(section, data_start, count, &normalized)?;
        let mut exact = Vec::new();
        let mut prefix = Vec::new();

        while index < count {
            let (key, original, entry_id) = Self::word_at(section, data_start, index)?;
            if !key.starts_with(&normalized) {
                break;
            }
            let is_exact = key == normalized;
            if !is_exact && prefix.len() >= limit {
                break;
            }

            let result = SearchResult {
                normalized: key.to_string(),
                headword: original.to_string(),
                entry_id,
            };
            if is_exact {
                exact.push(result.clone());
            }
            if prefix.len() < limit {
                prefix.push(result);
            }
            index += 1;
        }

        Ok(LookupResults { exact, prefix })
    }

    pub fn lookup_exact(&self, query: &str) -> Result<Vec<SearchResult>, PackError> {
        Ok(self.lookup(query, 0)?.exact)
    }

    pub fn lookup_prefix(&self, query: &str, limit: usize) -> Result<Vec<SearchResult>, PackError> {
        Ok(self.lookup(query, limit)?.prefix)
    }
}
