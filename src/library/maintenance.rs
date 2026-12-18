use super::*;
use clap::Args;
use futures_util::TryStreamExt;
use laravel::console::Console;

#[derive(Debug, Clone, Default, Args)]
pub struct Selection {
    pub model_type: Option<String>,
    pub collection_name: Option<String>,
    #[arg(long, value_delimiter = ',')]
    pub ids: Vec<i64>,
    #[arg(long)]
    pub starting_from_id: Option<i64>,
    #[arg(short = 'X', long)]
    pub exclude_starting_id: bool,
}
impl Selection {
    fn matches(&self, media: &Media) -> bool {
        self.model_type
            .as_ref()
            .is_none_or(|kind| *kind == media.owner.kind)
            && self
                .collection_name
                .as_ref()
                .is_none_or(|name| *name == media.collection_name)
            && (self.ids.is_empty() || self.ids.contains(&media.id))
            && self.starting_from_id.is_none_or(|id| {
                if self.exclude_starting_id {
                    media.id > id
                } else {
                    media.id >= id
                }
            })
    }
}

#[derive(Debug, Default, Serialize)]
pub struct MaintenanceReport {
    pub processed: u64,
    pub files: Vec<(String, String)>,
    pub errors: Vec<(i64, String)>,
}

impl MediaLibrary {
    /// Remove derivatives whose conversion definitions no longer apply. Register models first.
    pub async fn clean_deprecated(
        &self,
        selection: &Selection,
        dry_run: bool,
    ) -> Result<MaintenanceReport> {
        let mut report = MaintenanceReport::default();
        let mut after = 0;
        loop {
            let rows = self.media_page(after).await?;
            if rows.is_empty() {
                break;
            }
            for mut media in rows {
                after = media.id;
                if !selection.matches(&media) {
                    continue;
                }
                let definitions: BTreeSet<_> = self
                    .conversions_for(&media)
                    .into_iter()
                    .map(|conversion| conversion.name)
                    .collect();
                let mut paths = Vec::new();
                media.generated_conversions.retain(|name, path| {
                    if definitions.contains(name) {
                        true
                    } else {
                        paths.push(path.clone());
                        false
                    }
                });
                media.responsive_images.retain(|name, images| {
                    if name.is_empty() || definitions.contains(name) {
                        true
                    } else {
                        paths.extend(images.iter().map(|image| image.path.clone()));
                        false
                    }
                });
                let placeholder_count = media.placeholders.len();
                media
                    .placeholders
                    .retain(|name, _| name.is_empty() || definitions.contains(name));
                if paths.is_empty() && placeholder_count == media.placeholders.len() {
                    continue;
                }
                report.files.extend(
                    paths
                        .iter()
                        .map(|path| (media.conversions_disk.clone(), path.clone())),
                );
                if !dry_run {
                    let revision = media.revision;
                    media.revision += 1;
                    media.updated_at = now().max(media.updated_at.saturating_add(1));
                    if self.repository.update(&media, revision).await? != 1 {
                        return Err(Error::Conflict(media.id));
                    }
                    self.delete_derivatives_after_commit(&media.conversions_disk, paths)
                        .await?;
                }
                report.processed += 1;
            }
        }
        Ok(report)
    }

    pub async fn clear(&self, selection: &Selection) -> Result<u64> {
        let mut processed = 0;
        let mut after = 0;
        loop {
            let rows = self.media_page(after).await?;
            if rows.is_empty() {
                break;
            }
            for row in rows {
                after = row.id;
                if selection.matches(&row) {
                    self.delete_media(row.id).await?;
                    processed += 1;
                }
            }
        }
        Ok(processed)
    }

    /// Sweep only an explicitly package-owned prefix, with writers and workers stopped.
    /// Filesystem writes cannot participate in SQLite rollback, so cancelled transactions and
    /// interrupted conversions may leave unreferenced files for this operation to remove.
    pub async fn clean_unreferenced(
        &self,
        disk: &str,
        prefix: &str,
        dry_run: bool,
    ) -> Result<MaintenanceReport> {
        validate_path(prefix)?;
        let mut referenced = BTreeSet::new();
        let mut after = 0;
        loop {
            let rows = self.media_page(after).await?;
            if rows.is_empty() {
                break;
            }
            for row in rows {
                after = row.id;
                let media = row;
                if media.disk == disk {
                    referenced.insert(media.original_path);
                }
                if media.conversions_disk == disk {
                    referenced.extend(media.generated_conversions.into_values());
                    referenced.extend(
                        media
                            .responsive_images
                            .into_values()
                            .flatten()
                            .map(|image| image.path),
                    );
                }
            }
        }
        let disk_handle = self.resolve_disk(disk).await?;
        let mut stream = disk_handle.all_files(prefix);
        let mut report = MaintenanceReport::default();
        while let Some(path) = stream.try_next().await? {
            if path.starts_with(&format!("{prefix}/")) && !referenced.contains(&path) {
                report.files.push((disk.into(), path.clone()));
                if !dry_run {
                    disk_handle.delete(&path).await?;
                }
            }
        }
        report.processed = report.files.len() as u64;
        Ok(report)
    }
}

#[derive(clap::Parser)]
#[command(
    name = "media-library:clear",
    about = "Delete selected media and queue file cleanup"
)]
pub(crate) struct Clear {
    #[command(flatten)]
    selection: Selection,
    #[arg(long)]
    force: bool,
}
#[laravel::console::command]
impl Clear {
    async fn handle(
        self,
        console: &mut Console,
        library: Inject<MediaLibrary>,
        config: laravel::config::Section<laravel::config::app::App>,
    ) -> laravel::Result<()> {
        if config.env.is_production() && !self.force {
            return Err(Error::Invalid("production maintenance requires --force".into()).into());
        }
        console.line(format!(
            "{} media deleted",
            library.clear(&self.selection).await?
        ));
        Ok(())
    }
}

#[derive(clap::Parser)]
#[command(
    name = "media-library:regenerate",
    about = "Regenerate image conversions"
)]
pub(crate) struct Regenerate {
    #[command(flatten)]
    selection: Selection,
    #[arg(long, value_delimiter = ',')]
    only: Vec<String>,
    #[arg(long)]
    only_missing: bool,
    #[arg(long)]
    queue_all: bool,
    #[arg(long)]
    with_responsive_images: bool,
    #[arg(long)]
    force: bool,
}
#[laravel::console::command]
impl Regenerate {
    async fn handle(
        self,
        console: &mut Console,
        library: Inject<MediaLibrary>,
        config: laravel::config::Section<laravel::config::app::App>,
    ) -> laravel::Result<()> {
        if config.env.is_production() && !self.force {
            return Err(Error::Invalid("production maintenance requires --force".into()).into());
        }
        let mut after = 0;
        let mut count = 0;
        loop {
            let rows = library.media_page(after).await?;
            if rows.is_empty() {
                break;
            }
            for row in rows {
                after = row.id;
                if !self.selection.matches(&row) {
                    continue;
                }
                if self.queue_all {
                    for conversion in library.conversions_for(&row) {
                        if (!self.only.is_empty() && !self.only.contains(&conversion.name))
                            || (self.only_missing
                                && library.conversion_exists(&row, &conversion.name).await?
                                && (!conversion.responsive
                                    || library
                                        .responsive_images_exist(&row, &conversion.name)
                                        .await?))
                        {
                            continue;
                        }
                        library.dispatch_conversion(row.id, conversion).await?;
                    }
                } else {
                    library
                        .regenerate(
                            row.id,
                            &self.only.iter().map(String::as_str).collect::<Vec<_>>(),
                            self.only_missing,
                        )
                        .await?;
                }
                if self.with_responsive_images
                    && (!self.only_missing || !library.responsive_images_exist(&row, "").await?)
                {
                    if self.queue_all {
                        library.dispatch_responsive(row.id).await?;
                    } else {
                        library.run_responsive(row.id).await?;
                    }
                }
                count += 1;
            }
        }
        console.line(format!("{count} media processed"));
        Ok(())
    }
}

#[derive(clap::Parser)]
#[command(
    name = "media-library:clean",
    about = "Sweep a package-owned storage prefix; stop writers first"
)]
pub(crate) struct Clean {
    #[arg(
        required_unless_present = "deprecated_conversions",
        conflicts_with = "deprecated_conversions"
    )]
    disk: Option<String>,
    #[arg(
        long,
        required_unless_present = "deprecated_conversions",
        conflicts_with = "deprecated_conversions"
    )]
    exclusive_prefix: Option<String>,
    #[arg(long)]
    deprecated_conversions: bool,
    #[arg(long)]
    dry_run: bool,
    #[arg(long)]
    force: bool,
}
#[laravel::console::command]
impl Clean {
    async fn handle(
        self,
        console: &mut Console,
        library: Inject<MediaLibrary>,
        config: laravel::config::Section<laravel::config::app::App>,
    ) -> laravel::Result<()> {
        if config.env.is_production() && !self.force {
            return Err(Error::Invalid("production maintenance requires --force".into()).into());
        }
        let report = if self.deprecated_conversions {
            library
                .clean_deprecated(&Selection::default(), self.dry_run)
                .await?
        } else {
            let disk = self
                .disk
                .ok_or_else(|| Error::Invalid("missing disk".into()))?;
            let prefix = self
                .exclusive_prefix
                .ok_or_else(|| Error::Invalid("missing prefix".into()))?;
            library
                .clean_unreferenced(&disk, &prefix, self.dry_run)
                .await?
        };
        console.line(serde_json::to_string(&report)?);
        Ok(())
    }
}
