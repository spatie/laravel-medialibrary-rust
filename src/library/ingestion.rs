use super::*;

impl MediaLibrary {
    pub fn add_media<'a>(
        &'a self,
        owner: &ModelRef,
        path: impl AsRef<Path>,
    ) -> Result<FileAdder<'a>> {
        let path = path.as_ref();
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| Error::Invalid("file name is not UTF-8".into()))?;
        let mut adder = self.add_media_from_stream(owner, name, std::fs::File::open(path)?)?;
        adder.source = Some(path.to_owned());
        Ok(adder)
    }
    pub fn copy_media<'a>(
        &'a self,
        owner: &ModelRef,
        path: impl AsRef<Path>,
    ) -> Result<FileAdder<'a>> {
        Ok(self.add_media(owner, path)?.preserving_original())
    }
    pub fn add_media_from_bytes<'a>(
        &'a self,
        owner: &ModelRef,
        name: impl Into<String>,
        bytes: impl Into<Vec<u8>>,
    ) -> FileAdder<'a> {
        FileAdder::new(
            self,
            owner.clone(),
            name.into(),
            Input::Bytes(std::io::Cursor::new(bytes.into())),
        )
    }
    pub fn add_media_from_string<'a>(&'a self, owner: &ModelRef, text: &str) -> FileAdder<'a> {
        self.add_media_from_bytes(owner, "text.txt", text.as_bytes())
    }
    pub fn add_media_from_stream<'a>(
        &'a self,
        owner: &ModelRef,
        name: impl Into<String>,
        stream: impl Read,
    ) -> Result<FileAdder<'a>> {
        Ok(FileAdder::new(
            self,
            owner.clone(),
            name.into(),
            Input::spool(stream, self.config.max_file_size)?,
        ))
    }
    pub fn add_media_from_base64<'a>(
        &'a self,
        owner: &ModelRef,
        name: impl Into<String>,
        encoded: &str,
    ) -> Result<FileAdder<'a>> {
        let encoded = if encoded.starts_with("data:") {
            encoded
                .split_once(";base64,")
                .ok_or_else(|| Error::Invalid("expected base64 data URI".into()))?
                .1
        } else {
            encoded
        };
        if encoded.len() as u64 > self.config.max_file_size.div_ceil(3).saturating_mul(4) {
            return Err(Error::TooBig {
                actual: encoded.len() as u64 * 3 / 4,
                maximum: self.config.max_file_size,
            });
        }
        self.add_media_from_stream(
            owner,
            name,
            base64::read::DecoderReader::new(
                encoded.as_bytes(),
                &base64::engine::general_purpose::STANDARD,
            ),
        )
    }
    pub async fn add_media_from_url<'a>(
        &'a self,
        owner: &ModelRef,
        url: &str,
    ) -> Result<FileAdder<'a>> {
        let (name, mut file) = self
            .downloader
            .clone()
            .fetch(url.to_owned(), self.config.max_file_size)
            .await?;
        self.validate_size(file.as_file().metadata()?.len())?;
        file.rewind()?;
        Ok(FileAdder::new(
            self,
            owner.clone(),
            name,
            Input::Spool(file),
        ))
    }
    pub async fn add_media_from_disk<'a>(
        &'a self,
        owner: &ModelRef,
        disk: &str,
        path: &str,
    ) -> Result<FileAdder<'a>> {
        let resolved = self.resolve_disk(disk).await?;
        let bytes = resolved
            .get_with_limit(path, self.config.max_file_size)
            .await?;
        let mut adder = self.add_media_from_bytes(
            owner,
            path.rsplit('/').next().unwrap_or(path),
            bytes.to_vec(),
        );
        adder.disk_source = Some((resolved, path.into()));
        Ok(adder)
    }
    pub fn add_media_from_upload<'a>(
        &'a self,
        owner: &ModelRef,
        upload: &laravel::http::UploadedFile,
    ) -> Result<FileAdder<'a>> {
        self.add_media_from_stream(
            owner,
            upload.client_name(),
            std::fs::File::open(upload.path())?,
        )
    }
    pub(super) fn validate_size(&self, size: u64) -> Result<()> {
        if size > self.config.max_file_size {
            Err(Error::TooBig {
                actual: size,
                maximum: self.config.max_file_size,
            })
        } else {
            Ok(())
        }
    }
    pub(super) fn validate_extension(&self, name: &str) -> Result<()> {
        let parts: Vec<_> = name
            .split('.')
            .skip(1)
            .map(str::to_ascii_lowercase)
            .collect();
        if parts.iter().any(|part| {
            self.config
                .disallowed_extensions
                .iter()
                .any(|extension| extension.trim_start_matches('.').eq_ignore_ascii_case(part))
        }) {
            return Err(Error::Rejected("dangerous extension".into()));
        }
        if let Some(allowed) = &self.config.allowed_extensions
            && !allowed.is_empty()
            && !parts.last().is_some_and(|part| {
                allowed
                    .iter()
                    .any(|extension| extension.trim_start_matches('.').eq_ignore_ascii_case(part))
            })
        {
            return Err(Error::Rejected("extension is not allowed".into()));
        }
        Ok(())
    }
}
