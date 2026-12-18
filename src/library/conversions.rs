use super::*;

impl MediaLibrary {
    pub(super) fn conversions_for(&self, media: &Media) -> Vec<Conversion> {
        let mut conversions = BTreeMap::new();
        let model_conversions = self
            .model_conversions
            .get(&(media.owner.kind.clone(), media.owner.id.clone()))
            .map(|generate| generate(media))
            .unwrap_or_default();
        for conversion in self
            .conversions
            .get(&media.owner.kind)
            .into_iter()
            .flatten()
            .chain(model_conversions.iter())
            .chain(
                self.collection(&media.owner, &media.collection_name)
                    .conversions
                    .iter(),
            )
        {
            if conversion.applies_to(&media.collection_name) {
                conversions.insert(conversion.name.clone(), conversion.clone());
            }
        }
        conversions.into_values().collect()
    }

    pub(super) async fn schedule(
        &self,
        media: &Media,
        responsive: bool,
        copied: &BTreeSet<String>,
    ) -> Result<()> {
        for conversion in self.conversions_for(media) {
            conversion.validate()?;
            if copied.contains(&conversion.name) {
                continue;
            }
            let scheduling = match conversion.scheduling {
                Scheduling::Default if self.config.queue_conversions_by_default => {
                    Scheduling::Queued
                }
                Scheduling::Default => Scheduling::Immediate,
                scheduling => scheduling,
            };
            match scheduling {
                Scheduling::Queued => self.dispatch_conversion(media.id, conversion).await?,
                Scheduling::Deferred => {
                    return Err(Error::Invalid(
                        "deferred conversions are unsupported; use queued or immediate scheduling"
                            .into(),
                    ));
                }
                Scheduling::Immediate | Scheduling::Default => {
                    let library = self.clone();
                    let id = media.id;
                    db::after_commit(move || async move {
                        library.run_conversion(id, conversion).await?;
                        Ok(())
                    })
                    .await?;
                }
            }
        }
        if responsive {
            if self.config.responsive_images_scheduling == Scheduling::Deferred {
                return Err(Error::Invalid("deferred responsive images are unsupported; use queued or immediate scheduling".into()));
            }
            if self.config.responsive_images_scheduling == Scheduling::Queued {
                self.dispatch_responsive(media.id).await?;
            } else {
                let library = self.clone();
                let id = media.id;
                db::after_commit(move || async move {
                    library.run_responsive(id).await?;
                    Ok(())
                })
                .await?;
            }
        }
        Ok(())
    }

    pub async fn regenerate(&self, id: i64, names: &[&str], only_missing: bool) -> Result<Media> {
        let media = self.find(id).await?;
        for conversion in self.conversions_for(&media) {
            if !names.is_empty() && !names.contains(&conversion.name.as_str()) {
                continue;
            }
            if !only_missing || !self.conversion_exists(&media, &conversion.name).await? {
                self.run_conversion(id, conversion).await?;
            } else if conversion.responsive
                && !self
                    .responsive_images_exist(&media, &conversion.name)
                    .await?
            {
                self.generate_responsive_images(id, &conversion.name)
                    .await?;
            }
        }
        self.find(id).await
    }

    pub async fn conversion_exists(&self, media: &Media, name: &str) -> Result<bool> {
        match media.generated_conversions.get(name) {
            Some(path) => {
                self.resolve_disk(&media.conversions_disk)
                    .await?
                    .exists(path)
                    .await
            }
            None => Ok(false),
        }
    }
    pub async fn responsive_images_exist(&self, media: &Media, conversion: &str) -> Result<bool> {
        let Some(images) = media
            .responsive_images
            .get(conversion)
            .filter(|images| !images.is_empty())
        else {
            return Ok(false);
        };
        let disk = self.resolve_disk(&media.conversions_disk).await?;
        for image in images {
            if !disk.exists(&image.path).await? {
                return Ok(false);
            }
        }
        Ok(true)
    }

    pub async fn perform_conversion(&self, id: i64, conversion: &Conversion) -> Result<()> {
        conversion.validate()?;
        let media = self.find(id).await?;
        if !self.processor.supports(&media.mime_type) {
            return Ok(());
        }
        let original = self.download(&media, "").await?.bytes;
        let mut conversion = conversion.clone();
        let kept = conversion
            .kept_original_format(&media.file_name)
            .map(|(format, extension)| (format, extension.to_owned()));
        if let Some((format, _)) = &kept {
            conversion.format = *format;
        }
        let mut manipulations = crate::php::conversion_manipulations(&media, &conversion.name)?;
        // PHP's persisted operations override the same operations in conversion definitions.
        conversion.manipulations.retain(|defined| {
            !manipulations
                .iter()
                .any(|stored| std::mem::discriminant(defined) == std::mem::discriminant(stored))
        });
        manipulations.extend(media.manipulations.get("*").cloned().unwrap_or_default());
        manipulations.extend(
            media
                .manipulations
                .get(&conversion.name)
                .cloned()
                .unwrap_or_default(),
        );
        manipulations.extend(conversion.manipulations.clone());
        conversion.manipulations = manipulations;
        crate::ConversionWillStart {
            media: media.clone(),
            conversion: conversion.clone(),
        }
        .dispatch()
        .await?;
        self.event("media.conversion_will_start", &media).await?;
        let processor = self.processor.clone();
        let mime = media.mime_type.clone();
        let options = conversion.clone();
        let bytes = tokio::task::spawn_blocking(move || {
            let mut bytes = processor.convert(&original, &mime, &options)?;
            if options.optimize {
                let temporary = tempfile::Builder::new()
                    .suffix(&format!(".{}", options.format.extension()))
                    .tempfile()?;
                std::fs::write(temporary.path(), &bytes)?;
                spatie_image_optimizer::OptimizerChainFactory::with_quality(options.quality)?
                    .optimize(temporary.path())?;
                bytes = crate::conversion::read_encoded(temporary.path())?;
            }
            Ok::<_, Error>(bytes)
        })
        .await
        .map_err(|error| Error::Conversion(error.to_string()))??;
        let extension = kept.map_or_else(
            || conversion.format.extension().to_owned(),
            |(_, extension)| extension,
        );
        let name = self
            .file_namer
            .conversion_file_name(&media, &conversion.name, &extension);
        validate_file_name(&name)?;
        // Each attempt writes a new key, so a stale worker cannot overwrite a newer conversion.
        let path = if self.repository.uses_php_paths() {
            format!(
                "{}/{}",
                self.path_generator.conversions_directory(&media),
                name
            )
        } else {
            format!(
                "{}/{}/{}",
                self.path_generator.conversions_directory(&media),
                uuid::Uuid::new_v4(),
                name
            )
        };
        validate_path(&path)?;
        let disk = self.resolve_disk(&media.conversions_disk).await?;
        disk.put(&path, bytes).await?;
        self.apply_visibility(&media.conversions_disk, &disk.scoped_path(&path))
            .await?;
        // Another conversion or a reorder may have written the row during the image work: apply
        // this conversion to the row as it is now, locked, rather than to the row read above.
        let written = Box::pin(db::transaction(async |_| {
            let Some(mut next) = self.find_for_update(id).await? else {
                return Ok(Written::Deleted);
            };
            // A rename or new manipulations since the read make this result stale: write
            // nothing, so the retry converts the row as it is now.
            if !same_source(&next, &media) {
                return Ok(Written::Stale {
                    discard: self.owns_stale_output(&next, &media),
                });
            }
            let mut obsolete: Vec<_> = next
                .generated_conversions
                .insert(conversion.name.clone(), path.clone())
                .into_iter()
                .filter(|previous| previous != &path)
                .collect();
            if !conversion.responsive {
                obsolete.extend(
                    next.responsive_images
                        .remove(&conversion.name)
                        .into_iter()
                        .flatten()
                        .map(|image| image.path),
                );
                next.placeholders.remove(&conversion.name);
            }
            let revision = next.revision;
            next.revision += 1;
            next.updated_at = now().max(next.updated_at.saturating_add(1));
            if self.repository.update(&next, revision).await? != 1 {
                return Err(Error::Conflict(id).into());
            }
            self.delete_derivatives_after_commit(&next.conversions_disk, obsolete)
                .await?;
            Ok(Written::Media(Box::new(next)))
        }))
        .await?;
        let next = match written {
            Written::Media(next) => *next,
            // The media was deleted during the conversion.
            Written::Deleted => {
                storage::disk(&media.conversions_disk)?
                    .delete(&path)
                    .await?;
                return Ok(());
            }
            Written::Stale { discard } => {
                if discard {
                    storage::disk(&media.conversions_disk)?
                        .delete(&path)
                        .await?;
                }
                return Err(Error::Conflict(id));
            }
        };
        crate::ConversionCompleted {
            media: next.clone(),
            conversion: conversion.clone(),
            path,
        }
        .dispatch()
        .await?;
        self.event("media.conversion_completed", &next).await?;
        if conversion.responsive {
            self.generate_responsive_images(id, &conversion.name)
                .await?;
        }
        Ok(())
    }

    pub async fn generate_responsive_images(&self, id: i64, conversion: &str) -> Result<()> {
        let media = self.find(id).await?;
        let download = self.download(&media, conversion).await?;
        let bytes = download.bytes;
        let (width, height) = image::ImageReader::new(std::io::Cursor::new(&bytes))
            .with_guessed_format()?
            .into_dimensions()?;
        crate::conversion::dimensions(width, height)?;
        let mut generated = Vec::new();
        let format = if self.repository.uses_php_paths() {
            match download.content_type.as_str() {
                "image/png" => crate::OutputFormat::Png,
                "image/webp" => crate::OutputFormat::Webp,
                "image/gif" => crate::OutputFormat::Gif,
                "image/avif" => crate::OutputFormat::Avif,
                "image/tiff" => crate::OutputFormat::Tiff,
                "image/bmp" => crate::OutputFormat::Bmp,
                _ => crate::OutputFormat::Jpeg,
            }
        } else {
            crate::OutputFormat::Jpeg
        };
        for target in self
            .width_calculator
            .widths(bytes.len() as u64, width, height)
        {
            if target == 0 || target > width {
                return Err(Error::Invalid(
                    "responsive width must be within the original width".into(),
                ));
            }
            let options = Conversion::new("responsive")
                .width(target)
                .format(format)
                .non_queued()
                .non_optimized();
            let output = self
                .processor
                .convert(&bytes, &download.content_type, &options)?;
            let (_, height) = image::ImageReader::new(std::io::Cursor::new(&output))
                .with_guessed_format()?
                .into_dimensions()?;
            let name = if self.repository.uses_php_paths() {
                self.file_namer.php_responsive_file_name(
                    &media,
                    conversion,
                    target,
                    height,
                    format.extension(),
                )
            } else {
                self.file_namer
                    .responsive_file_name(&media, conversion, target, height)
            };
            validate_file_name(&name)?;
            let path = if self.repository.uses_php_paths() {
                format!(
                    "{}/{name}",
                    self.path_generator.responsive_directory(&media)
                )
            } else {
                format!(
                    "{}/{}/{name}",
                    self.path_generator.responsive_directory(&media),
                    uuid::Uuid::new_v4()
                )
            };
            validate_path(&path)?;
            let disk = self.resolve_disk(&media.conversions_disk).await?;
            disk.put(&path, output).await?;
            self.apply_visibility(&media.conversions_disk, &disk.scoped_path(&path))
                .await?;
            generated.push(ResponsiveImage {
                path,
                width: target,
                height,
            });
        }
        let placeholder = if self.config.tiny_placeholders {
            let mut placeholder = self.placeholder.generate(&bytes)?;
            if self.repository.uses_php_paths()
                && !placeholder.starts_with("data:image/svg+xml;base64,")
            {
                use base64::Engine;
                let source = placeholder
                    .replace('&', "&amp;")
                    .replace('"', "&quot;")
                    .replace('<', "&lt;")
                    .replace('>', "&gt;");
                let svg = format!(
                    "<svg xmlns=\"http://www.w3.org/2000/svg\" xmlns:xlink=\"http://www.w3.org/1999/xlink\" viewBox=\"0 0 {width} {height}\"><image width=\"{width}\" height=\"{height}\" xlink:href=\"{source}\"/></svg>"
                );
                placeholder = format!(
                    "data:image/svg+xml;base64,{}",
                    base64::engine::general_purpose::STANDARD.encode(svg)
                );
            }
            Some(placeholder)
        } else {
            None
        };
        // Apply the images to the row as it is now, locked: a conversion or a reorder may have
        // written it since it was read above.
        let paths: Vec<_> = generated.iter().map(|image| image.path.clone()).collect();
        let written = Box::pin(db::transaction(async |_| {
            let Some(mut next) = self.find_for_update(id).await? else {
                return Ok(Written::Deleted);
            };
            // Images of an original or conversion replaced since the read are stale: write
            // nothing, so the retry generates them from the file as it is now.
            if !same_source(&next, &media)
                || source(&next, conversion) != source(&media, conversion)
            {
                return Ok(Written::Stale {
                    discard: self.owns_stale_output(&next, &media),
                });
            }
            let previous = next
                .responsive_images
                .insert(conversion.into(), generated)
                .unwrap_or_default();
            match placeholder {
                Some(placeholder) => next.placeholders.insert(conversion.into(), placeholder),
                None => next.placeholders.remove(conversion),
            };
            let revision = next.revision;
            next.revision += 1;
            next.updated_at = now().max(next.updated_at.saturating_add(1));
            if self.repository.update(&next, revision).await? != 1 {
                return Err(Error::Conflict(id).into());
            }
            let retained: BTreeSet<_> = next
                .responsive_images
                .values()
                .flatten()
                .map(|image| image.path.clone())
                .collect();
            self.delete_derivatives_after_commit(
                &next.conversions_disk,
                previous
                    .into_iter()
                    .map(|image| image.path)
                    .filter(|path| !retained.contains(path))
                    .collect(),
            )
            .await?;
            Ok(Written::Media(Box::new(next)))
        }))
        .await?;
        let next = match written {
            Written::Media(next) => *next,
            // The media was deleted while its images were generated.
            Written::Deleted => {
                self.delete_files(&media.conversions_disk, paths).await?;
                return Ok(());
            }
            Written::Stale { discard } => {
                if discard {
                    self.delete_files(&media.conversions_disk, paths).await?;
                }
                return Err(Error::Conflict(id));
            }
        };
        self.event("media.responsive_images_generated", &next).await
    }

    pub(super) async fn delete_derivatives_after_commit(
        &self,
        disk: &str,
        paths: Vec<String>,
    ) -> Result<()> {
        let disk = disk.to_owned();
        let library = self.clone();
        db::after_commit(move || async move {
            let disk = library.resolve_disk(&disk).await?;
            for path in paths {
                disk.delete(&path).await?;
            }
            Ok(())
        })
        .await?;
        Ok(())
    }
}

/// What a conversion found when it went to write its result onto the row.
enum Written {
    Media(Box<Media>),
    Deleted,
    Stale { discard: bool },
}

/// The file that the responsive images of `conversion` are generated from.
fn source<'a>(media: &'a Media, conversion: &str) -> Option<&'a String> {
    if conversion.is_empty() {
        Some(&media.original_path)
    } else {
        media.generated_conversions.get(conversion)
    }
}

/// Whether `next` still has the original and manipulations that `read` was converted from.
fn same_source(next: &Media, read: &Media) -> bool {
    next.file_name == read.file_name
        && next.original_path == read.original_path
        && next.manipulations == read.manipulations
        // The PHP layout keeps its manipulations here, untranslated.
        && next.attributes.get("_php_manipulations") == read.attributes.get("_php_manipulations")
}

impl MediaLibrary {
    /// Whether the files of a stale conversion of `read` belong to that conversion alone, so it
    /// can remove them. Native paths are unique per attempt. PHP paths derive from the file name:
    /// with the name unchanged, a newer conversion writes the same path, so the files stay.
    fn owns_stale_output(&self, next: &Media, read: &Media) -> bool {
        !self.repository.uses_php_paths() || next.file_name != read.file_name
    }

    async fn delete_files(&self, disk: &str, paths: Vec<String>) -> Result<()> {
        let disk = storage::disk(disk)?;
        for path in paths {
            disk.delete(&path).await?;
        }
        Ok(())
    }
}
