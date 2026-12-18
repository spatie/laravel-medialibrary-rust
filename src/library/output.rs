use super::*;

impl MediaLibrary {
    pub fn get_path<'a>(&self, media: &'a Media, conversion: &str) -> Result<(&'a str, &'a str)> {
        if conversion.is_empty() {
            Ok((&media.disk, &media.original_path))
        } else {
            Ok((
                &media.conversions_disk,
                media
                    .generated_conversions
                    .get(conversion)
                    .ok_or_else(|| Error::Conversion(conversion.into()))?,
            ))
        }
    }
    async fn url_for(&self, disk: &str, path: &str, updated_at: u64) -> Result<String> {
        let version = self.config.version_urls.then_some(updated_at);
        if let Some(generator) = &self.url_generator {
            let scoped = if self.disk_provider.is_some() {
                self.resolve_disk(disk).await?.scoped_path(path)
            } else {
                path.to_owned()
            };
            return generator.url(disk, &scoped, version);
        }
        let mut url = self.resolve_disk(disk).await?.url(path).await?;
        if let Some(version) = version {
            url.push(if url.contains('?') { '&' } else { '?' });
            url.push_str(&format!("v={version}"));
        }
        Ok(url)
    }
    pub async fn get_url(&self, media: &Media, conversion: &str) -> Result<String> {
        let (disk, path) = self.get_path(media, conversion)?;
        self.url_for(disk, path, media.updated_at).await
    }
    pub async fn get_available_url(&self, media: &Media, conversions: &[&str]) -> Result<String> {
        for conversion in conversions {
            if media.has_generated_conversion(conversion) {
                return self.get_url(media, conversion).await;
            }
        }
        self.get_url(media, "").await
    }
    pub async fn get_temporary_url(
        &self,
        media: &Media,
        conversion: &str,
        expires_at: u64,
    ) -> Result<String> {
        let (disk, path) = self.get_path(media, conversion)?;
        if let Some(generator) = &self.url_generator {
            let scoped = if self.disk_provider.is_some() {
                self.resolve_disk(disk).await?.scoped_path(path)
            } else {
                path.to_owned()
            };
            return generator.temporary_url(disk, &scoped, expires_at);
        }
        let seconds =
            i64::try_from(expires_at).map_err(|_| Error::Invalid("expiry overflow".into()))?;
        let expires = laravel::time::Timestamp::from_second(seconds)
            .map_err(|_| Error::Invalid("expiry overflow".into()))?;
        self.resolve_disk(disk)
            .await?
            .temporary_url(path, expires)
            .await
    }
    pub async fn get_first_media_url(
        &self,
        owner: &ModelRef,
        collection: &str,
        conversion: &str,
    ) -> Result<String> {
        if let Some(media) = self.get_first_media(owner, collection).await? {
            return self.get_available_url(&media, &[conversion]).await;
        }
        let collection = self.collection(owner, collection);
        Ok(collection
            .fallback_urls
            .get(conversion)
            .or_else(|| collection.fallback_urls.get(""))
            .cloned()
            .unwrap_or_default())
    }
    pub async fn get_first_media_path(
        &self,
        owner: &ModelRef,
        collection: &str,
        conversion: &str,
    ) -> Result<String> {
        if let Some(media) = self.get_first_media(owner, collection).await? {
            let conversion = if media.has_generated_conversion(conversion) {
                conversion
            } else {
                ""
            };
            return Ok(self.get_path(&media, conversion)?.1.into());
        }
        let collection = self.collection(owner, collection);
        Ok(collection
            .fallback_paths
            .get(conversion)
            .or_else(|| collection.fallback_paths.get(""))
            .cloned()
            .unwrap_or_default())
    }
    pub async fn download(&self, media: &Media, conversion: &str) -> Result<Download> {
        let (disk, path) = self.get_path(media, conversion)?;
        let bytes = self
            .resolve_disk(disk)
            .await?
            .get_with_limit(path, self.config.max_file_size)
            .await?
            .to_vec();
        Ok(Download {
            file_name: path.rsplit('/').next().unwrap_or(&media.file_name).into(),
            content_type: file_format::FileFormat::from_bytes(&bytes)
                .media_type()
                .into(),
            bytes,
        })
    }
    pub async fn stream(
        &self,
        media: &Media,
        conversion: &str,
    ) -> Result<laravel::storage::ReadFile> {
        let (disk, path) = self.get_path(media, conversion)?;
        self.resolve_disk(disk).await?.read_stream(path).await
    }
    pub fn response(
        &self,
        media: &Media,
        conversion: &str,
        inline: bool,
    ) -> Result<laravel::storage::FileResponse> {
        if self.disk_provider.is_some() {
            return Err(Error::Invalid(
                "response() cannot resolve a custom DiskProvider; use response_async()".into(),
            ));
        }
        let (disk, path) = self.get_path(media, conversion)?;
        let disk = storage::disk(disk)?;
        Self::build_response(disk, path, media, conversion, inline)
    }
    /// Build a file response using the configured `DiskProvider` when present.
    pub async fn response_async(
        &self,
        media: &Media,
        conversion: &str,
        inline: bool,
    ) -> Result<laravel::storage::FileResponse> {
        let (disk, path) = self.get_path(media, conversion)?;
        let resolved = self.resolve_disk(disk).await?;
        let scoped = resolved.scoped_path(path);
        Self::build_response(resolved.disk, &scoped, media, conversion, inline)
    }
    fn build_response(
        disk: storage::Disk,
        path: &str,
        media: &Media,
        conversion: &str,
        inline: bool,
    ) -> Result<laravel::storage::FileResponse> {
        let response = if inline {
            disk.response(path)?
        } else {
            disk.download(path)?
        };
        Ok(if conversion.is_empty() {
            response.content_type(&media.mime_type)
        } else {
            response
        })
    }
    pub fn attachment(&self, media: &Media, conversion: &str) -> Result<laravel::mail::Attachment> {
        if self.disk_provider.is_some() {
            return Err(Error::Invalid(
                "attachment() cannot resolve a custom DiskProvider; use attachment_async()".into(),
            ));
        }
        let (disk, path) = self.get_path(media, conversion)?;
        let attachment = laravel::mail::Attachment::from_storage_disk(disk, path);
        Ok(if conversion.is_empty() {
            attachment.content_type(&media.mime_type)
        } else {
            attachment
        })
    }
    /// Build a mail attachment using the configured `DiskProvider` when present.
    pub async fn attachment_async(
        &self,
        media: &Media,
        conversion: &str,
    ) -> Result<laravel::mail::Attachment> {
        if self.disk_provider.is_none() {
            return self.attachment(media, conversion);
        }
        let (disk, path) = self.get_path(media, conversion)?;
        let bytes = self
            .resolve_disk(disk)
            .await?
            .get_with_limit(path, self.config.max_file_size)
            .await?;
        let file_name = path.rsplit('/').next().unwrap_or(&media.file_name);
        let attachment = laravel::mail::Attachment::from_bytes(bytes, file_name);
        Ok(if conversion.is_empty() {
            attachment.content_type(&media.mime_type)
        } else {
            attachment
        })
    }
    async fn zip_entries(&self, media: &[Media]) -> Result<Vec<(String, Box<dyn Read + Send>)>> {
        use futures_util::TryStreamExt;
        use tokio::io::AsyncWriteExt;
        let names = crate::archive::names(media, self.file_namer.as_ref())?;
        let mut entries = Vec::new();
        for (name, media) in names.into_iter().zip(media) {
            let mut file = self.stream(media, "").await?;
            let temporary = tempfile::NamedTempFile::new()?;
            let mut writer = tokio::fs::File::from_std(temporary.reopen()?);
            while let Some(chunk) = file.stream.try_next().await? {
                writer.write_all(&chunk).await?;
            }
            writer.flush().await?;
            entries.push((name, Box::new(temporary) as Box<dyn Read + Send>));
        }
        Ok(entries)
    }
    pub async fn download_zip(&self, media: &[Media], output: impl Write) -> Result<()> {
        self.download_zip_with_options(media, output, zip::write::SimpleFileOptions::default())
            .await
    }
    pub async fn download_zip_with_options(
        &self,
        media: &[Media],
        output: impl Write,
        options: zip::write::SimpleFileOptions,
    ) -> Result<()> {
        crate::archive::write(
            self.zip_entries(media)
                .await?
                .into_iter()
                .map(|(name, reader)| (name, Ok(reader))),
            output,
            options,
        )
    }
    pub async fn zip_response(
        &self,
        media: &[Media],
        file_name: &str,
        options: zip::write::SimpleFileOptions,
    ) -> Result<laravel::http::Streamed> {
        validate_file_name(file_name)?;
        let mut reader = crate::archive::stream(self.zip_entries(media).await?, options);
        let encoded = url::form_urlencoded::byte_serialize(file_name.as_bytes())
            .collect::<String>()
            .replace('+', "%20");
        Ok(laravel::http::Streamed::channel(move |sender| async move {
            loop {
                let (returned, bytes) = tokio::task::spawn_blocking(move || {
                    let mut bytes = vec![0; 65536];
                    let size = reader.read(&mut bytes)?;
                    bytes.truncate(size);
                    Ok::<_, std::io::Error>((reader, bytes))
                })
                .await
                .map_err(std::io::Error::other)??;
                reader = returned;
                if bytes.is_empty() {
                    break;
                }
                sender.send(bytes).await?;
            }
            Ok(())
        })
        .content_type("application/zip")
        .with_header(
            "content-disposition",
            format!("attachment; filename*=UTF-8''{encoded}"),
        ))
    }
    pub async fn srcset(&self, media: &Media, conversion: &str) -> Result<String> {
        let mut entries = Vec::new();
        for image in media
            .responsive_images
            .get(conversion)
            .into_iter()
            .flatten()
        {
            entries.push(format!(
                "{} {}w",
                self.url_for(&media.conversions_disk, &image.path, media.updated_at)
                    .await?,
                image.width
            ));
        }
        Ok(entries.join(", "))
    }

    /// Sign every responsive image for the original (`""`) or a named conversion.
    /// `expires_at` is a Unix timestamp in seconds. `None` uses the configured lifetime.
    /// Signing options are passed unchanged to the URL generator's responsive signer.
    ///
    /// Returns an error if signing fails, the expiry overflows, or options are supplied
    /// without a custom signer. Native disk signing does not accept options.
    pub async fn get_responsive_image_temporary_urls(
        &self,
        media: &Media,
        conversion: &str,
        expires_at: Option<u64>,
        options: &[(&str, &str)],
    ) -> Result<Vec<String>> {
        let expires_at = match expires_at {
            Some(expiry) => expiry,
            None => self
                .config
                .temporary_url_default_lifetime
                .checked_mul(60)
                .and_then(|seconds| now().checked_add(seconds))
                .ok_or_else(|| Error::Invalid("expiry overflow".into()))?,
        };
        let mut resolved = None;
        let mut urls = Vec::new();
        for image in media
            .responsive_images
            .get(conversion)
            .into_iter()
            .flatten()
        {
            let scoped = if self.disk_provider.is_some() {
                if resolved.is_none() {
                    resolved = Some(self.resolve_disk(&media.conversions_disk).await?);
                }
                resolved.as_ref().unwrap().scoped_path(&image.path)
            } else {
                image.path.clone()
            };
            if let Some(signed) = self.url_generator.as_ref().and_then(|generator| {
                generator.responsive_image_temporary_url(
                    &media.conversions_disk,
                    &scoped,
                    expires_at,
                    options,
                )
            }) {
                urls.push(signed?);
            } else {
                if !options.is_empty() {
                    return Err(Error::Invalid(
                        "temporary URL options require a responsive image signer".into(),
                    ));
                }
                let seconds = i64::try_from(expires_at)
                    .map_err(|_| Error::Invalid("expiry overflow".into()))?;
                let expires = laravel::time::Timestamp::from_second(seconds)
                    .map_err(|_| Error::Invalid("expiry overflow".into()))?;
                if resolved.is_none() {
                    resolved = Some(self.resolve_disk(&media.conversions_disk).await?);
                }
                urls.push(
                    resolved
                        .as_ref()
                        .unwrap()
                        .temporary_url(&image.path, expires)
                        .await?,
                );
            }
        }
        Ok(urls)
    }

    /// Build a width-descriptor srcset using temporary URLs for every responsive image.
    /// Accepts the same expiration and signing options as
    /// [`Self::get_responsive_image_temporary_urls`], and returns the same signing errors.
    /// Public srcsets and automatic image rendering remain unchanged.
    pub async fn get_temporary_srcset(
        &self,
        media: &Media,
        conversion: &str,
        expires_at: Option<u64>,
        options: &[(&str, &str)],
    ) -> Result<String> {
        let urls = self
            .get_responsive_image_temporary_urls(media, conversion, expires_at, options)
            .await?;
        Ok(urls
            .into_iter()
            .zip(
                media
                    .responsive_images
                    .get(conversion)
                    .into_iter()
                    .flatten(),
            )
            .map(|(url, image)| format!("{url} {}w", image.width))
            .collect::<Vec<_>>()
            .join(", "))
    }

    pub async fn img(
        &self,
        media: &Media,
        conversion: &str,
        attributes: &[(&str, &str)],
    ) -> Result<String> {
        let mut html = format!(
            "<img src=\"{}\" alt=\"{}\"",
            escape(&self.get_url(media, conversion).await?),
            escape(&media.name)
        );
        let srcset = self.srcset(media, conversion).await?;
        if !srcset.is_empty() {
            html.push_str(&format!(" srcset=\"{}\" sizes=\"100vw\"", escape(&srcset)));
        }
        for (name, value) in attributes {
            if name.is_empty()
                || !name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || b"-_".contains(&byte))
                || name.to_ascii_lowercase().starts_with("on")
                || matches!(
                    name.to_ascii_lowercase().as_str(),
                    "src" | "srcset" | "alt" | "sizes" | "style"
                )
            {
                return Err(Error::Invalid("unsafe or reserved image attribute".into()));
            }
            html.push_str(&format!(" {name}=\"{}\"", escape(value)));
        }
        html.push('>');
        if let Some(placeholder) = media.placeholders.get(conversion) {
            let valid = [
                "data:image/jpeg;base64,",
                "data:image/png;base64,",
                "data:image/webp;base64,",
            ]
            .into_iter()
            .chain(
                self.repository
                    .uses_php_paths()
                    .then_some("data:image/svg+xml;base64,"),
            )
            .any(|prefix| {
                placeholder.strip_prefix(prefix).is_some_and(|data| {
                    data.bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || b"+/=".contains(&byte))
                })
            });
            if !valid {
                return Err(Error::Invalid(
                    "placeholder must be a base64 image data URI".into(),
                ));
            }
            if let Some(image) = media
                .responsive_images
                .get(conversion)
                .and_then(|images| images.first())
            {
                html.insert_str(
                    4,
                    &format!(" width=\"{}\" height=\"{}\"", image.width, image.height),
                );
            }
            Ok(format!(
                "<span data-media-progressive><img data-media-placeholder src=\"{}\" alt=\"\" aria-hidden=\"true\">{html}</span>",
                escape(placeholder)
            ))
        } else {
            Ok(html)
        }
    }
}

fn escape(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\'', "&#39;")
}
