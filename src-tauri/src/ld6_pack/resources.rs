use super::format::{
    PackError, RESOURCE_RECORD_HEADER, ResourceData, ResourceInfo, normalize_resource_path,
    read_u32, read_u64,
};
use super::reader::PackReader;

impl PackReader {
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
