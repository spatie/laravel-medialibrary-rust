use super::*;

impl<'a> FileAdder<'a> {
    pub(super) fn new(
        library: &'a MediaLibrary,
        owner: ModelRef,
        file_name: String,
        input: Input,
    ) -> Self {
        Self {
            library,
            owner,
            file_name,
            input,
            name: None,
            custom_properties: json!({}),
            manipulations: BTreeMap::new(),
            php_manipulations: None,
            source: None,
            disk_source: None,
            preserve: false,
            copy_conversions_from: None,
            conversions_disk: None,
            responsive: false,
            order: None,
            uuid: None,
        }
    }
    pub fn using_name(mut self, name: impl Into<String>) -> Self {
        self.name = Some(name.into());
        self
    }
    pub fn using_file_name(mut self, name: impl Into<String>) -> Self {
        self.file_name = name.into();
        self
    }
    pub fn preserving_original(mut self) -> Self {
        self.preserve = true;
        self
    }
    pub fn with_custom_properties(mut self, properties: Value) -> Self {
        self.custom_properties = properties;
        self
    }
    pub fn with_manipulations(
        mut self,
        name: impl Into<String>,
        manipulations: Vec<crate::Manipulation>,
    ) -> Self {
        self.manipulations.insert(name.into(), manipulations);
        self
    }
    pub fn storing_conversions_on_disk(mut self, disk: impl Into<String>) -> Self {
        self.conversions_disk = Some(disk.into());
        self
    }
    pub fn with_responsive_images(mut self) -> Self {
        self.responsive = true;
        self
    }
    pub fn set_order(mut self, order: i64) -> Self {
        self.order = Some(order);
        self
    }

    /// Persist the original and schedule derivatives through the configured framework services.
    pub async fn to_media_collection(
        mut self,
        collection: &str,
        disk: Option<&str>,
    ) -> Result<Media> {
        let library = self.library;
        let file_name = crate::storage::strip_invisible_characters(&self.file_name);
        self.file_name = library.file_namer.original_file_name(&file_name);
        validate_file_name(&self.file_name)?;
        library.validate_extension(&self.file_name)?;
        let size = self.input.len()?;
        library.validate_size(size)?;
        if !self.custom_properties.is_object() {
            return Err(Error::Invalid("custom properties must be an object".into()));
        }
        let options = library.collection(&self.owner, collection);
        let mime = self.input.mime()?;
        let info = FileInfo {
            file_name: &self.file_name,
            mime_type: &mime,
            size,
        };
        if (!options.mime_types.is_empty() && !options.mime_types.contains(&mime))
            || options
                .accepts
                .as_ref()
                .is_some_and(|accepts| !accepts(&info))
        {
            return Err(Error::Rejected(collection.into()));
        }
        let requested_disk = disk
            .map(str::to_owned)
            .or(options.disk.clone())
            .unwrap_or_else(|| library.config.disk.clone());
        let disk = library.pin_disk(&requested_disk).await?;
        let conversions_disk = match self
            .conversions_disk
            .or(options.conversions_disk.clone())
            .or(library.config.conversions_disk.clone())
        {
            Some(name) => library.pin_disk(&name).await?,
            None => disk.clone(),
        };
        let resolved_disk = library.resolve_disk(&disk).await?;
        if conversions_disk != disk {
            library.resolve_disk(&conversions_disk).await?;
        }
        self.input.rewind()?;
        let timestamp = now();
        let name = self.name.unwrap_or_else(|| {
            Path::new(&self.file_name)
                .file_stem()
                .unwrap_or_default()
                .to_string_lossy()
                .into_owned()
        });
        let mut media = Media {
            id: 0,
            revision: 0,
            attributes: Default::default(),
            uuid: self.uuid.unwrap_or_else(uuid::Uuid::new_v4),
            owner: self.owner,
            collection_name: collection.into(),
            name,
            file_name: self.file_name,
            mime_type: mime,
            disk,
            conversions_disk,
            size,
            order_column: self.order.unwrap_or(0),
            custom_properties: self.custom_properties,
            manipulations: self.manipulations,
            original_path: String::new(),
            generated_conversions: BTreeMap::new(),
            responsive_images: BTreeMap::new(),
            placeholders: BTreeMap::new(),
            created_at: timestamp,
            updated_at: timestamp,
        };
        if let Some(manipulations) = self.php_manipulations {
            media
                .attributes
                .insert("_php_manipulations".into(), manipulations);
        }
        // Nested uploads and moves must not embed the ingestion transaction on their stack.
        let result = Box::pin(db::transaction(async |_| {
            let existing = library.get_media(&media.owner, collection).await?;
            if self.order.is_none() {
                media.order_column = existing
                    .iter()
                    .map(|media| media.order_column)
                    .max()
                    .unwrap_or(0)
                    .checked_add(1)
                    .ok_or_else(|| Error::Invalid("order overflow".into()))?;
            }
            media.id = library.repository.insert(&media).await?;
            if library.repository.uses_php_paths() {
                media = library
                    .repository
                    .find(media.id)
                    .await?
                    .ok_or(Error::NotFound(media.id))?;
                validate_file_name(&media.file_name)?;
                library.validate_extension(&media.file_name)?;
            }
            // UUID keys don't depend on a rolled-back sequence value being reused.
            // A move keeps its public UUID but must not overwrite the source's storage key.
            let storage_key = if self.uuid.is_some() {
                uuid::Uuid::new_v4()
            } else {
                media.uuid
            };
            media.original_path = if library.repository.uses_php_paths() {
                format!(
                    "{}/{}",
                    library.path_generator.directory(&media),
                    media.file_name
                )
            } else {
                format!(
                    "{}/{}/{}",
                    library.path_generator.directory(&media),
                    storage_key,
                    media.file_name
                )
            };
            validate_path(&media.original_path)?;
            match &mut self.input {
                Input::Bytes(bytes) => {
                    resolved_disk
                        .put(&media.original_path, std::mem::take(bytes.get_mut()))
                        .await?
                }
                Input::Spool(file) => {
                    resolved_disk
                        .write_stream(
                            &media.original_path,
                            tokio_util::io::ReaderStream::new(tokio::fs::File::from_std(
                                file.reopen()?,
                            )),
                        )
                        .await?
                }
            }
            library
                .apply_visibility(
                    &media.disk,
                    &resolved_disk.scoped_path(&media.original_path),
                )
                .await?;
            let responsive = self.responsive || options.responsive;
            let copied = if let Some(source) = &self.copy_conversions_from {
                library
                    .copy_derivatives(source, &mut media, responsive)
                    .await?
            } else {
                BTreeSet::new()
            };
            if library.repository.update(&media, 0).await? != 1 {
                return Err(Error::Conflict(media.id).into());
            }
            library
                .schedule(
                    &media,
                    responsive && !media.responsive_images.contains_key(""),
                    &copied,
                )
                .await?;
            if let Some(maximum) = options.keep_latest {
                let remove = existing
                    .len()
                    .saturating_add(1)
                    .saturating_sub(maximum.get());
                for old in existing.iter().take(remove) {
                    library.delete_media(old.id).await?;
                }
            }
            library.event("media.added", &media).await?;
            if !self.preserve {
                let source = self.source.take();
                let remote = self.disk_source.take();
                db::after_commit(move || async move {
                    if let Some(path) = source {
                        tokio::fs::remove_file(path).await?;
                    }
                    if let Some((disk, path)) = remote {
                        disk.delete(&path).await?;
                    }
                    Ok(())
                })
                .await?;
            }
            Ok(())
        }))
        .await;
        if let Err(error) = result {
            // AfterCommitError means the row is durable; never delete its original.
            if !media.original_path.is_empty() && library.repository.find(media.id).await?.is_none()
            {
                library.remove_exact_files(&media).await?;
            }
            return Err(error.into());
        }
        library.find(media.id).await
    }
}
