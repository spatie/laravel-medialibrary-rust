use super::*;
use futures_util::{FutureExt, StreamExt, stream};

struct DerivativeCopy {
    name: String,
    conversion: Option<String>,
    responsive: Option<Vec<ResponsiveImage>>,
    files: Vec<(String, String)>,
}

impl MediaLibrary {
    pub(super) async fn copy_derivatives(
        &self,
        source: &Media,
        media: &mut Media,
        responsive: bool,
    ) -> Result<BTreeSet<String>> {
        if source.conversions_disk != media.conversions_disk {
            return Ok(BTreeSet::new());
        }
        let source_definitions = self.conversions_for(source);
        let mut groups = Vec::new();
        for conversion in self.conversions_for(media) {
            conversion.validate()?;
            let Some(path) = source.generated_conversions.get(&conversion.name) else {
                continue;
            };
            let Some(defined) = source_definitions
                .iter()
                .find(|defined| defined.name == conversion.name)
            else {
                continue;
            };
            let extension = conversion
                .kept_original_format(&media.file_name)
                .map_or(conversion.format.extension(), |(_, extension)| extension);
            let source_extension = defined
                .kept_original_format(&source.file_name)
                .map_or(defined.format.extension(), |(_, extension)| extension);
            if extension != source_extension
                || Path::new(path).extension().and_then(|value| value.to_str()) != Some(extension)
                || (conversion.responsive
                    && !source.responsive_images.contains_key(&conversion.name))
            {
                continue;
            }
            let name = self
                .file_namer
                .conversion_file_name(media, &conversion.name, extension);
            validate_file_name(&name)?;
            let directory = self.path_generator.conversions_directory(media);
            let destination = if self.repository.uses_php_paths() {
                format!("{directory}/{name}")
            } else {
                format!("{directory}/{}/{name}", uuid::Uuid::new_v4())
            };
            let mut group = DerivativeCopy {
                name: conversion.name,
                conversion: Some(destination.clone()),
                responsive: None,
                files: vec![(path.clone(), destination)],
            };
            if conversion.responsive {
                self.add_responsive_copies(source, media, &mut group)?;
            }
            groups.push(group);
        }
        if responsive
            && source.file_name == media.file_name
            && source.responsive_images.contains_key("")
        {
            let mut group = DerivativeCopy {
                name: String::new(),
                conversion: None,
                responsive: None,
                files: Vec::new(),
            };
            self.add_responsive_copies(source, media, &mut group)?;
            groups.push(group);
        }
        for (_, destination) in groups.iter().flat_map(|group| &group.files) {
            validate_path(destination)?;
        }
        let disk = self.resolve_disk(&media.conversions_disk).await?;
        // Disk::copy uses CopyObject for S3, including encoded source keys.
        // Keep requests bounded and finish every request before deciding which groups to publish.
        let files: Vec<_> = groups
            .iter()
            .flat_map(|group| group.files.clone())
            .collect();
        let failed: BTreeSet<_> = stream::iter(files)
            .map(|(source, destination)| {
                let disk = disk.clone();
                let disk_name = media.conversions_disk.clone();
                async move {
                    let result = async {
                        disk.copy(&source, &destination).await?;
                        self.apply_visibility(&disk_name, &disk.scoped_path(&destination))
                            .await
                    }
                    .await;
                    result.err().map(|_| destination)
                }
                .boxed()
            })
            .buffer_unordered(10)
            .filter_map(async |failure| failure)
            .collect()
            .await;
        let mut copied = BTreeSet::new();
        for group in groups {
            if group.files.iter().any(|(_, path)| failed.contains(path)) {
                // A partial group is regenerated. Remove its successful copies as well.
                for (_, path) in group.files {
                    disk.delete(&path).await?;
                }
                continue;
            }
            if let Some(path) = group.conversion {
                media.generated_conversions.insert(group.name.clone(), path);
                copied.insert(group.name.clone());
            }
            if let Some(images) = group.responsive {
                media.responsive_images.insert(group.name.clone(), images);
                if self.config.tiny_placeholders
                    && let Some(placeholder) = source.placeholders.get(&group.name)
                {
                    media.placeholders.insert(group.name, placeholder.clone());
                }
            }
        }
        Ok(copied)
    }

    fn add_responsive_copies(
        &self,
        source: &Media,
        media: &Media,
        group: &mut DerivativeCopy,
    ) -> Result<()> {
        let mut images = Vec::new();
        for image in &source.responsive_images[&group.name] {
            let name = image.path.rsplit('/').next().unwrap_or(&image.path);
            validate_file_name(name)?;
            let directory = self.path_generator.responsive_directory(media);
            let path = if self.repository.uses_php_paths() {
                format!("{directory}/{name}")
            } else {
                format!("{directory}/{}/{name}", uuid::Uuid::new_v4())
            };
            group.files.push((image.path.clone(), path.clone()));
            images.push(ResponsiveImage {
                path,
                width: image.width,
                height: image.height,
            });
        }
        group.responsive = Some(images);
        Ok(())
    }
}
