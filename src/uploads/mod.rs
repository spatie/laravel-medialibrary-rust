//! Session-bound temporary uploads and validated collection synchronization.
mod http;
mod model;
mod validation;

pub use http::{COMPONENT_SCRIPT, COMPONENT_STYLES, discard, routes, upload};
pub use model::{TemporaryUpload, TemporaryUploadModel};
pub use validation::UploadRules;

use crate::{Conversion, Error, Fit, Media, MediaLibrary, ModelRef, Result};
use laravel::db;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{collections::BTreeSet, marker::PhantomData};
use uuid::Uuid;

/// An untrusted form item. File metadata is always read from storage, not this payload.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MediaRequestItem {
    pub uuid: Uuid,
    pub name: String,
    pub order: i64,
    #[serde(default = "properties")]
    pub custom_properties: Value,
}

fn properties() -> Value {
    serde_json::json!({})
}

/// Register the same configured instance in handlers, workers and maintenance commands.
#[derive(Clone)]
pub struct TemporaryUploads<M = TemporaryUpload> {
    pub library: MediaLibrary,
    pub rules: UploadRules,
    pub disk: Option<String>,
    pub preview: Option<Conversion>,
    model: PhantomData<M>,
}

impl<M: TemporaryUploadModel> TemporaryUploads<M> {
    pub fn new(library: MediaLibrary) -> Result<Self> {
        if M::META.connection.is_some() {
            return Err(Error::Invalid(
                "temporary uploads require the default transaction connection".into(),
            ));
        }
        Ok(Self {
            library,
            rules: UploadRules::default(),
            disk: None,
            preview: Some(
                Conversion::new("preview")
                    .fit(Fit::Crop, 300, 300)
                    .non_queued(),
            ),
            model: PhantomData,
        })
    }

    /// The server generates UUIDs; clients cannot overwrite another upload's identity.
    pub async fn create(
        &self,
        session: &str,
        file_name: &str,
        input: impl std::io::Read,
        name: &str,
    ) -> Result<Media> {
        if session.is_empty() {
            return Err(Error::Invalid("an active session is required".into()));
        }
        let mut input = crate::input::Input::spool(input, self.library.config.max_file_size)?;
        self.rules
            .validate_file(file_name, &input.mime()?, input.len()?)?;
        if self.rules.width.is_some() || self.rules.height.is_some() {
            let (width, height) = image::ImageReader::new(std::io::BufReader::new(&mut input))
                .with_guessed_format()?
                .into_dimensions()?;
            self.rules.validate_dimensions(width, height)?;
            std::io::Seek::rewind(&mut input)?;
        }
        // Keep nested transaction state out of the caller's async stack frame.
        let media = Box::pin(db::transaction(async |_| {
            let create: laravel::model::CreateBuilder<M> = M::upload_query().create().into();
            let row = create
                .set(M::SESSION, session.to_owned())
                .set(M::CREATED_AT, timestamp())
                .await?;
            let owner = ModelRef::from_model(&row)?;
            let library = &self.library;
            let mut adder = library.add_media_from_stream(&owner, file_name, &mut input)?;
            if !name.is_empty() {
                adder = adder.using_name(name);
            }
            let media =
                Box::pin(adder.to_media_collection("default", self.disk.as_deref())).await?;
            M::upload_query()
                .filter(M::META.key.eq(*M::META.key.get(&row)))
                .update_values(
                    db::Values::new()
                        .set(M::UUID.name(), media.uuid.to_string())
                        .set(M::MEDIA_ID.name(), media.id),
                )
                .await?;
            // A temporary upload is accepted only when its preview succeeds, not after commit.
            if let Some(preview) = &self.preview
                && let Err(error) = library.run_conversion(media.id, preview.clone()).await
            {
                library.remove_files(&library.find(media.id).await?).await?;
                return Err(
                    Error::Rejected(format!("preview could not be generated: {error}")).into(),
                );
            }
            Ok(media)
        }))
        .await?;
        self.library.find(media.id).await
    }

    async fn pending(&self, session: &str, uuid: Uuid) -> Result<(M, Media)> {
        let row = M::upload_query()
            .filter(M::UUID.eq(uuid.to_string()))
            .filter(M::SESSION.eq(session))
            .first()
            .await?
            .ok_or_else(|| Error::Rejected("upload not found in this session".into()))?;
        if *M::CREATED_AT.get(&row) <= timestamp().saturating_sub(86_400) {
            return Err(Error::Rejected(
                "upload expired; upload the file again".into(),
            ));
        }
        let media_id = M::MEDIA_ID
            .get(&row)
            .ok_or_else(|| Error::Rejected("upload is incomplete".into()))?;
        let media = self.library.find(media_id).await?;
        if media.uuid != uuid || media.owner != ModelRef::from_model(&row)? {
            return Err(Error::Rejected("upload identity changed".into()));
        }
        Ok((row, media))
    }

    pub async fn discard(&self, session: &str, uuid: Uuid) -> Result<()> {
        Box::pin(db::transaction(async |_| {
            let (row, media) = self.pending(session, uuid).await?;
            self.consume(&row).await?;
            self.library.delete_media(media.id).await?;
            Ok(())
        }))
        .await?;
        Ok(())
    }

    async fn consume(&self, row: &M) -> Result<()> {
        let count = M::upload_query()
            .filter(M::META.key.eq(*M::META.key.get(row)))
            .delete()
            .await?;
        if count != 1 {
            return Err(Error::Rejected("upload already attached or removed".into()));
        }
        Ok(())
    }

    /// Call only after authorizing access to the destination model. Sync removes omitted items;
    /// add preserves them. Session identity must come from the server, never request input.
    pub async fn attach(
        &self,
        session: &str,
        owner: &ModelRef,
        collection: &str,
        items: &[MediaRequestItem],
        sync: bool,
        rules: &UploadRules,
    ) -> Result<Vec<Media>> {
        let mut seen = BTreeSet::new();
        if items
            .iter()
            .any(|item| !seen.insert(item.uuid) || !item.custom_properties.is_object())
        {
            return Err(Error::Rejected(
                "items require distinct UUIDs and object properties".into(),
            ));
        }
        Box::pin(db::transaction(async |_| {
            let existing = self.library.get_media(owner, collection).await?;
            let mut resolved = Vec::new();
            for item in items {
                let (row, media) =
                    if let Some(media) = existing.iter().find(|media| media.uuid == item.uuid) {
                        (None, media.clone())
                    } else {
                        let (row, media) = self.pending(session, item.uuid).await?;
                        (Some(row), media)
                    };
                rules.validate_file(&media.file_name, &media.mime_type, media.size)?;
                if rules.width.is_some() || rules.height.is_some() {
                    let bytes = self.library.download(&media, "").await?.bytes;
                    let image = crate::conversion::decode(&bytes)?;
                    rules.validate_dimensions(image.width(), image.height())?;
                }
                resolved.push((row, media));
            }
            rules.validate_group(
                resolved.iter().map(|(_, media)| media).chain(
                    existing
                        .iter()
                        .filter(|media| !sync && !seen.contains(&media.uuid)),
                ),
            )?;
            let mut attached = Vec::new();
            for (item, (row, mut media)) in items.iter().zip(resolved) {
                media.name = item.name.clone();
                media.order_column = item.order;
                media.custom_properties = item.custom_properties.clone();
                self.library.save(&mut media).await?;
                if let Some(row) = row {
                    self.consume(&row).await?;
                    // Move preserves the UUID without copying untrusted identity fields.
                    media = Box::pin(self.library.move_media(media.id, owner, collection, None))
                        .await?;
                }
                attached.push(media);
            }
            if sync {
                for media in existing {
                    if !seen.contains(&media.uuid) {
                        self.library.delete_media(media.id).await?;
                    }
                }
            }
            attached.sort_by_key(|media| (media.order_column, media.id));
            Ok(attached)
        }))
        .await
        .map_err(Into::into)
    }

    /// Schedule daily in the application's scheduler. Files use the ordinary after-commit cleanup job.
    pub async fn prune(&self) -> Result<usize> {
        let mut count = 0;
        loop {
            let rows = M::upload_query()
                .filter(M::CREATED_AT.le(timestamp().saturating_sub(86_400)))
                .limit(128)
                .get()
                .await?;
            if rows.is_empty() {
                return Ok(count);
            }
            for row in rows {
                Box::pin(db::transaction(async |_| {
                    self.consume(&row).await?;
                    self.library
                        .delete_owner(&ModelRef::from_model(&row)?, false)
                        .await?;
                    Ok(())
                }))
                .await?;
                count += 1;
            }
        }
    }
}

fn timestamp() -> i64 {
    laravel::now().timestamp().as_second()
}
