use super::*;
use futures_util::future::BoxFuture;

impl MediaLibrary {
    pub async fn find(&self, id: i64) -> Result<Media> {
        self.repository
            .find(id)
            .await?
            .map(|media| self.hydrate(media))
            .ok_or(Error::NotFound(id))
    }
    /// The row as it is now, locked until the surrounding transaction ends.
    pub(super) async fn find_for_update(&self, id: i64) -> Result<Option<Media>> {
        Ok(self
            .repository
            .find_for_update(id)
            .await?
            .map(|media| self.hydrate(media)))
    }
    pub async fn get_media(&self, owner: &ModelRef, collection: &str) -> Result<Vec<Media>> {
        let mut media: Vec<_> = self
            .repository
            .get(owner, collection)
            .await?
            .into_iter()
            .map(|media| self.hydrate(media))
            .collect();
        media.sort_by_key(|media| (media.order_column, media.id));
        Ok(media)
    }
    /// Load a collection for many owners with one query per owner type, in the owners' order.
    pub async fn get_media_for_owners(
        &self,
        owners: &[ModelRef],
        collection: &str,
    ) -> Result<Vec<Vec<Media>>> {
        let mut media: Vec<_> = self
            .repository
            .get_many(owners, collection)
            .await?
            .into_iter()
            .map(|media| self.hydrate(media))
            .collect();
        media.sort_by_key(|media| (media.order_column, media.id));
        let mut grouped: BTreeMap<(String, ModelKey), Vec<Media>> = BTreeMap::new();
        for item in media {
            grouped
                .entry((item.owner.kind.clone(), item.owner.id.clone()))
                .or_default()
                .push(item);
        }
        Ok(owners
            .iter()
            .map(|owner| {
                grouped
                    .get(&(owner.kind.clone(), owner.id.clone()))
                    .cloned()
                    .unwrap_or_default()
            })
            .collect())
    }
    pub async fn find_as<M: serde::de::DeserializeOwned>(&self, id: i64) -> Result<M> {
        Ok(serde_json::from_value(serde_json::to_value(
            self.find(id).await?,
        )?)?)
    }
    pub async fn save_as<M: Serialize + serde::de::DeserializeOwned>(
        &self,
        model: &mut M,
    ) -> Result<()> {
        let mut media: Media = serde_json::from_value(serde_json::to_value(&*model)?)?;
        self.save(&mut media).await?;
        *model = serde_json::from_value(serde_json::to_value(media)?)?;
        Ok(())
    }
    pub async fn get_media_filtered(
        &self,
        owner: &ModelRef,
        collection: &str,
        filter: impl Fn(&Media) -> bool,
    ) -> Result<Vec<Media>> {
        Ok(self
            .get_media(owner, collection)
            .await?
            .into_iter()
            .filter(filter)
            .collect())
    }
    pub async fn get_first_media(
        &self,
        owner: &ModelRef,
        collection: &str,
    ) -> Result<Option<Media>> {
        Ok(self.get_media(owner, collection).await?.into_iter().next())
    }
    pub async fn get_last_media(
        &self,
        owner: &ModelRef,
        collection: &str,
    ) -> Result<Option<Media>> {
        Ok(self.get_media(owner, collection).await?.pop())
    }
    pub async fn has_media(&self, owner: &ModelRef, collection: &str) -> Result<bool> {
        Ok(!self.get_media(owner, collection).await?.is_empty())
    }
    pub async fn save(&self, media: &mut Media) -> Result<()> {
        db::transaction(async |_| {
            let existing = self
                .find_for_update(media.id)
                .await?
                .ok_or(Error::NotFound(media.id))?;
            if existing.owner != media.owner || existing.collection_name != media.collection_name {
                return Err(Error::Invalid(
                    "use move_media to change the owner or collection".into(),
                )
                .into());
            }
            if existing.original_path != media.original_path
                || existing.disk != media.disk
                || existing.conversions_disk != media.conversions_disk
                || existing.file_name != media.file_name
                || existing.uuid != media.uuid
                || existing.generated_conversions != media.generated_conversions
                || existing.responsive_images != media.responsive_images
            {
                return Err(Error::Invalid(
                    "use move_media or rename_media to change storage identity".into(),
                )
                .into());
            }
            let mut next = media.clone();
            next.revision = next
                .revision
                .checked_add(1)
                .ok_or_else(|| Error::Invalid("revision overflow".into()))?;
            next.updated_at = now().max(existing.updated_at.saturating_add(1));
            if self.repository.update(&next, media.revision).await? != 1 {
                return Err(Error::Conflict(media.id).into());
            }
            if existing.manipulations != next.manipulations {
                self.schedule(&next, false, &BTreeSet::new()).await?;
            }
            Ok(())
        })
        .await?;
        *media = self.find(media.id).await?;
        Ok(())
    }
    pub async fn delete_media(&self, id: i64) -> Result<()> {
        db::transaction(async |_| {
            let media = self.find(id).await?;
            self.dispatch_job(CleanupMedia {
                media: media.clone(),
            })
            .await?;
            self.repository.delete(id).await?;
            self.event("media.deleted", &media).await?;
            Ok(())
        })
        .await?;
        Ok(())
    }
    pub async fn clear_media_collection(&self, owner: &ModelRef, collection: &str) -> Result<()> {
        self.clear_media_collection_except(owner, collection, &[])
            .await
    }
    pub async fn clear_media_collection_except(
        &self,
        owner: &ModelRef,
        collection: &str,
        excluded: &[i64],
    ) -> Result<()> {
        db::transaction(async |_| {
            for media in self.get_media(owner, collection).await? {
                if !excluded.contains(&media.id) {
                    self.delete_media(media.id).await?;
                }
            }
            crate::CollectionCleared {
                owner: owner.clone(),
                collection: collection.into(),
                excluded: excluded.to_vec(),
            }
            .dispatch()
            .await?;
            Ok(())
        })
        .await?;
        Ok(())
    }
    /// Call from the owner's real `Hooks::deleting`, inside the owner's transaction.
    pub async fn delete_owner(&self, owner: &ModelRef, preserve_media: bool) -> Result<()> {
        if !preserve_media {
            self.clear_media_collection(owner, "*").await?;
        }
        Ok(())
    }
    pub async fn set_new_order(&self, owner: &ModelRef, ids: &[i64], start: i64) -> Result<()> {
        db::transaction(async |_| {
            let mut seen = BTreeSet::new();
            for (offset, id) in ids.iter().enumerate() {
                // Read and write each row under one lock, so a conversion that finishes in between
                // keeps its flag.
                let mut media = self
                    .find_for_update(*id)
                    .await?
                    .ok_or(Error::NotFound(*id))?;
                if media.owner != *owner || !seen.insert(*id) {
                    return Err(Error::Invalid(
                        "order requires distinct media owned by the model".into(),
                    )
                    .into());
                }
                media.order_column = start
                    .checked_add(offset as i64)
                    .ok_or_else(|| Error::Invalid("order overflow".into()))?;
                self.save(&mut media).await?;
            }
            Ok(())
        })
        .await?;
        Ok(())
    }
    pub async fn copy_to(
        &self,
        id: i64,
        owner: &ModelRef,
        collection: &str,
        disk: Option<&str>,
    ) -> Result<Media> {
        let media = self.find(id).await?;
        self.copy_media_to(media, owner, collection, disk, false)
            .await
    }
    /// Copy media with its generated conversions and eligible responsive images.
    ///
    /// Conversions match by name and output format. Callers must supply equivalent
    /// definitions because changed dimensions, watermarks and other operations are not detected.
    /// Missing or uncopyable groups are generated normally. Different derivative disks
    /// regenerate everything. A new filename regenerates the original's responsive images.
    pub async fn copy_with_conversions(
        &self,
        id: i64,
        owner: &ModelRef,
        collection: &str,
        disk: Option<&str>,
        file_name: Option<&str>,
    ) -> Result<Media> {
        let media = self.find(id).await?;
        let mut adder = self.media_copy_adder(&media, owner).await?;
        if let Some(file_name) = file_name {
            adder = adder.using_file_name(file_name);
        }
        adder.copy_conversions_from = Some(media);
        adder.to_media_collection(collection, disk).await
    }

    async fn media_copy_adder<'a>(
        &'a self,
        media: &Media,
        owner: &ModelRef,
    ) -> Result<FileAdder<'a>> {
        let download = self.download(media, "").await?;
        let mut adder = self
            .add_media_from_bytes(owner, &media.file_name, download.bytes)
            .using_name(&media.name)
            .set_order(media.order_column)
            .with_custom_properties(media.custom_properties.clone());
        adder.manipulations = media.manipulations.clone();
        adder.php_manipulations = media.attributes.get("_php_manipulations").cloned();
        Ok(adder)
    }

    async fn copy_media_to(
        &self,
        media: Media,
        owner: &ModelRef,
        collection: &str,
        disk: Option<&str>,
        preserve_uuid: bool,
    ) -> Result<Media> {
        let mut adder = self.media_copy_adder(&media, owner).await?;
        if preserve_uuid && !self.repository.uses_php_paths() {
            adder.uuid = Some(media.uuid);
        }
        adder.to_media_collection(collection, disk).await
    }
    pub async fn move_media(
        &self,
        id: i64,
        owner: &ModelRef,
        collection: &str,
        disk: Option<&str>,
    ) -> Result<Media> {
        db::transaction(async |_| {
            let original = self.find(id).await?;
            let copy = self
                .copy_media_to(original, owner, collection, disk, true)
                .await?;
            self.delete_media(id).await?;
            Ok(copy)
        })
        .await
        .map_err(Into::into)
    }
    pub fn rename_media<'a>(&'a self, id: i64, name: &'a str) -> BoxFuture<'a, Result<Media>> {
        // Bound layout depth for calls inside application transactions on the MSRV.
        Box::pin(async move {
            validate_file_name(name)?;
            self.validate_extension(name)?;
            let mut media = self.find(id).await?;
            if media.file_name == name {
                return Ok(media);
            }
            let previous_conversions = media.generated_conversions.clone();
            let previous = media.original_path.clone();
            let directory = previous
                .rsplit_once('/')
                .ok_or_else(|| Error::Invalid("original has no directory".into()))?
                .0;
            let next = if self.repository.uses_php_paths() {
                format!("{directory}/{name}")
            } else {
                format!("{directory}/{}/{name}", uuid::Uuid::new_v4())
            };
            let original_disk = self.resolve_disk(&media.disk).await?;
            original_disk.copy(&previous, &next).await?;
            self.apply_visibility(&media.disk, &original_disk.scoped_path(&next))
                .await?;
            media.file_name = name.into();
            media.original_path = next;
            if self.repository.uses_php_paths() {
                let renamed = self.hydrate(media.clone());
                let conversions_disk = if media.conversions_disk == media.disk {
                    original_disk.clone()
                } else {
                    self.resolve_disk(&media.conversions_disk).await?
                };
                for (conversion, previous) in &previous_conversions {
                    let next = &renamed.generated_conversions[conversion];
                    if next != previous {
                        if !conversions_disk.exists(previous).await? {
                            continue;
                        }
                        conversions_disk.copy(previous, next).await?;
                        self.apply_visibility(
                            &media.conversions_disk,
                            &conversions_disk.scoped_path(next),
                        )
                        .await?;
                    }
                }
                media.generated_conversions = renamed.generated_conversions;
            }
            media.revision += 1;
            media.updated_at = now().max(media.updated_at.saturating_add(1));
            if self.repository.update(&media, media.revision - 1).await? != 1 {
                return Err(Error::Conflict(id));
            }
            let obsolete = previous_conversions
                .into_iter()
                .filter_map(|(conversion, path)| {
                    (media.generated_conversions.get(&conversion) != Some(&path)).then_some(path)
                })
                .collect();
            self.delete_derivatives_after_commit(&media.conversions_disk, obsolete)
                .await?;
            db::after_commit(move || async move {
                original_disk.delete(&previous).await?;
                Ok(())
            })
            .await?;
            Ok(media)
        })
    }
}
