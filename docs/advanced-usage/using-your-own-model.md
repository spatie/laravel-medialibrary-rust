---
title: Using your own model
weight: 4
---

If you want media items stored in your own table, with your own methods, defaults or creating hooks, implement `MediaModel` on a native model. It maps the package's storage fields onto your model's typed columns:

```rust
use laravel::{db, model::{Column, model}};
use spatie_medialibrary::{Media, MediaModel};

#[model(table = "asset_media")]
pub struct AssetMedia {
    pub id: i64,
    pub owner_type: String,
    pub owner_key: String,
    pub collection: String,
    pub version: i64,
    pub snapshot: Media,
}

impl MediaModel for AssetMedia {
    const OWNER_KIND: Column<Self, String> = Self::owner_type;
    const OWNER_ID: Column<Self, String> = Self::owner_key;
    const COLLECTION: Column<Self, String> = Self::collection;
    const REVISION: Column<Self, i64> = Self::version;
    const DATA: Column<Self, Media> = Self::snapshot;

    fn media_query() -> db::Builder<Self> { Self::query() }
}

library.use_media_model::<AssetMedia>()?;
```

Create the custom table through an application migration. It needs an auto-incrementing `id`, string owner and collection columns, an integer revision and a JSON snapshot. The package migration still creates the default `media` table, but a library using a custom model does not write to it.

Any additional columns need native defaults, or values supplied by a native `Hooks::creating` implementation.

Register the configured library in the container through `with_services(|services| { services.instance(library); })`. Ingestion, queued jobs and maintenance all use this model mapping.

Models must use the application's default database connection and an `i64` media key, so package transactions stay atomic. `use_media_model` returns an error for a model with its own connection. Owner keys can still be integers, strings or UUIDs.

## Lifecycle hooks

Inserts run your native creating hooks. Revision-checked updates and deletes use native bulk queries, which don't run per-row updating or deleting hooks. Listen to package events for those operations instead. Changing extra columns is your application's responsibility.

## PHP-table models

When you share a PHP v11 table, implement `PhpMediaModel` instead of `MediaModel`, and select it with `use_php_media_model::<YourMedia>()`.

Its typed constants map each PHP column, including nullable timestamps and JSON fields. Its `OwnerKey` type and `owner_key` function select integer or string owner keys. `media_query` can apply your model's scopes and table mapping. Serialize the model's media columns using PHP's column names. See the public `PhpMediaRecord` implementation for the full mapping.

PHP-layout inserts use native creating hooks, so additional required columns must have defaults or be set by those hooks. Updates only touch package-owned mutable columns and don't overwrite extra columns. Like the snapshot repository, bulk updates and deletes don't invoke native per-row hooks.

If your application needs a different lifecycle or persistence policy, implement the public `Repository` trait and call `library.repository(...)`. Return `true` from `uses_php_paths` to derive PHP paths through the library's current strategies. Implement `find_for_update` with a row lock too: conversions and `set_new_order` read the media with it before they write, so they keep what another worker changed in the meantime. The default calls `find`, without a lock. The built-in repositories add `FOR UPDATE` to your `media_query`, so on PostgreSQL that query can't use `DISTINCT`, aggregates or an outer join.

`get_many` defaults to one `get` per distinct owner. Override it to load many owners in one query.

## Serializable projections

If you need a data projection rather than another ORM model, embed `Media` in a serializable type:

```rust
use serde::{Deserialize, Serialize};
use spatie_medialibrary::Media;

#[derive(Serialize, Deserialize)]
struct CreditedMedia {
    #[serde(flatten)]
    media: Media,
    #[serde(default)]
    credit: String,
}

let mut media_item = library.find_as::<CreditedMedia>(id).await?;
media_item.credit = "Jane Doe".into();
library.save_as(&mut media_item).await?;
```

Load the projection with `find_as`, change its fields, then call `save_as`. Conversions and maintenance preserve your custom fields.

For model-specific definitions, implement [`HasMedia`](../basic-usage/preparing-your-model.md) on the owner. Owner references accept integer or string and UUID keys.
