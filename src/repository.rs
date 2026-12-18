use crate::{Media, MediaRecord, ModelRef, Result};
use futures_util::future::BoxFuture;
use laravel::{
    db::{Builder, Values},
    model::{Column, CreateBuilder, Model},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    marker::PhantomData,
};

/// Map the package's fields onto an application's real `#[model]`.
/// Extra columns must have native defaults or be set by the model's creating hook.
/// Use the application's default database connection so package transactions remain atomic.
pub trait MediaModel: Model<Key = i64> {
    const OWNER_KIND: Column<Self, String>;
    const OWNER_ID: Column<Self, String>;
    const COLLECTION: Column<Self, String>;
    const REVISION: Column<Self, i64>;
    const DATA: Column<Self, Media>;

    fn media_query() -> Builder<Self>;
}

impl MediaModel for MediaRecord {
    const OWNER_KIND: Column<Self, String> = Self::owner_kind;
    const OWNER_ID: Column<Self, String> = Self::owner_id;
    const COLLECTION: Column<Self, String> = Self::collection_name;
    const REVISION: Column<Self, i64> = Self::revision;
    const DATA: Column<Self, Media> = Self::data;
    fn media_query() -> Builder<Self> {
        Self::query()
    }
}

/// Persistence for media. Implementations must use the default transaction connection.
/// `update` returns one on success and zero for a missing or conflicting row.
pub trait Repository: Send + Sync {
    /// PHP rows derive paths from the current path generator and conversion definitions.
    fn uses_php_paths(&self) -> bool {
        false
    }
    fn find(&self, id: i64) -> BoxFuture<'_, Result<Option<Media>>>;
    /// Like `find`, but locks the row until the surrounding transaction ends, so a writer that
    /// reads, changes and writes a row inside one transaction cannot lose a concurrent write.
    /// Call it inside a transaction on the default connection. SQLite has no row locks, but
    /// runs writers one at a time. Defaults to `find`, without a lock.
    fn find_for_update(&self, id: i64) -> BoxFuture<'_, Result<Option<Media>>> {
        self.find(id)
    }
    fn get<'a>(
        &'a self,
        owner: &'a ModelRef,
        collection: &'a str,
    ) -> BoxFuture<'a, Result<Vec<Media>>>;
    /// Load media for many owners at once. Override to avoid one query per owner.
    fn get_many<'a>(
        &'a self,
        owners: &'a [ModelRef],
        collection: &'a str,
    ) -> BoxFuture<'a, Result<Vec<Media>>> {
        Box::pin(async move {
            let mut media = Vec::new();
            let mut seen = BTreeSet::new();
            for owner in owners {
                if seen.insert((&owner.kind, &owner.id)) {
                    media.extend(self.get(owner, collection).await?);
                }
            }
            Ok(media)
        })
    }
    fn page(&self, after: i64) -> BoxFuture<'_, Result<Vec<Media>>>;
    fn insert<'a>(&'a self, media: &'a Media) -> BoxFuture<'a, Result<i64>>;
    fn update<'a>(&'a self, media: &'a Media, revision: i64) -> BoxFuture<'a, Result<u64>>;
    fn delete(&self, id: i64) -> BoxFuture<'_, Result<()>>;
}

pub(crate) fn keys_by_kind<K>(
    owners: &[ModelRef],
    key: impl Fn(&ModelRef) -> Result<K>,
) -> Result<BTreeMap<&String, Vec<K>>> {
    let mut keys: BTreeMap<_, Vec<K>> = BTreeMap::new();
    for owner in owners {
        keys.entry(&owner.kind).or_default().push(key(owner)?);
    }
    Ok(keys)
}

pub(crate) struct ModelRepository<M>(pub PhantomData<M>);

impl<M: MediaModel> Repository for ModelRepository<M> {
    fn find(&self, id: i64) -> BoxFuture<'_, Result<Option<Media>>> {
        Box::pin(async move {
            Ok(M::media_query()
                .find(id)
                .await?
                .map(|row| M::DATA.get(&row).clone()))
        })
    }
    fn find_for_update(&self, id: i64) -> BoxFuture<'_, Result<Option<Media>>> {
        Box::pin(async move {
            Ok(M::media_query()
                .filter(M::META.key.eq(id))
                .lock_for_update()
                .first()
                .await?
                .map(|row| M::DATA.get(&row).clone()))
        })
    }
    fn get<'a>(
        &'a self,
        owner: &'a ModelRef,
        collection: &'a str,
    ) -> BoxFuture<'a, Result<Vec<Media>>> {
        Box::pin(async move {
            let mut query = M::media_query()
                .filter(M::OWNER_KIND.eq(&owner.kind))
                .filter(M::OWNER_ID.eq(owner.stored_key()?));
            if collection != "*" {
                query = query.filter(M::COLLECTION.eq(collection));
            }
            Ok(query
                .get()
                .await?
                .into_iter()
                .map(|row| M::DATA.get(&row).clone())
                .collect())
        })
    }
    fn get_many<'a>(
        &'a self,
        owners: &'a [ModelRef],
        collection: &'a str,
    ) -> BoxFuture<'a, Result<Vec<Media>>> {
        Box::pin(async move {
            let mut media = Vec::new();
            for (kind, keys) in keys_by_kind(owners, ModelRef::stored_key)? {
                let mut query = M::media_query()
                    .filter(M::OWNER_KIND.eq(kind))
                    .filter(M::OWNER_ID.is_in(keys));
                if collection != "*" {
                    query = query.filter(M::COLLECTION.eq(collection));
                }
                media.extend(
                    query
                        .get()
                        .await?
                        .into_iter()
                        .map(|row| M::DATA.get(&row).clone()),
                );
            }
            Ok(media)
        })
    }
    fn page(&self, after: i64) -> BoxFuture<'_, Result<Vec<Media>>> {
        Box::pin(async move {
            Ok(M::media_query()
                .filter(M::META.key.gt(after))
                .order_by(M::META.key.asc())
                .limit(128)
                .get()
                .await?
                .into_iter()
                .map(|row| M::DATA.get(&row).clone())
                .collect())
        })
    }
    fn insert<'a>(&'a self, media: &'a Media) -> BoxFuture<'a, Result<i64>> {
        Box::pin(async move {
            let create: CreateBuilder<M> = M::media_query().create().into();
            let row = create
                .set(M::OWNER_KIND, media.owner.kind.clone())
                .set(M::OWNER_ID, media.owner.stored_key()?)
                .set(M::COLLECTION, media.collection_name.clone())
                .set(M::REVISION, media.revision)
                .set(M::DATA, media.clone())
                .await?;
            Ok(*M::META.key.get(&row))
        })
    }
    fn update<'a>(&'a self, media: &'a Media, revision: i64) -> BoxFuture<'a, Result<u64>> {
        Box::pin(async move {
            Ok(M::media_query()
                .filter(M::META.key.eq(media.id))
                .filter(M::REVISION.eq(revision))
                .update_values(
                    Values::new()
                        .set(M::REVISION.name(), media.revision)
                        .set(M::DATA.name(), media.clone()),
                )
                .await?)
        })
    }
    fn delete(&self, id: i64) -> BoxFuture<'_, Result<()>> {
        Box::pin(async move {
            M::media_query().filter(M::META.key.eq(id)).delete().await?;
            Ok(())
        })
    }
}
