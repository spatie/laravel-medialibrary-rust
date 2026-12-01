---
title: Using your own model
weight: 4
---

- Implement `MediaModel` to map storage fields onto a native model's typed columns. The model may use its own table, methods, defaults and creating hooks:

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

- Create the custom table through an application migration, with an auto-incrementing `id`, string owner/collection columns, integer revision and JSON snapshot. The package migration still creates the default `media` table; a custom library does not write to it.
- Additional columns need native defaults or values supplied by a native `Hooks::creating` implementation.
- Register the configured library in the container through `with_services(|services| { services.instance(library); })`. Ingestion, queued jobs and maintenance all use this model mapping.
- Models use the application's default database connection and an `i64` media key so package transactions remain atomic. Owner keys can still be integer, string or UUID.
- Inserts run native creating hooks. Revision-checked updates and deletes use native bulk queries, which do not run per-row updating/deleting hooks. Listen to package events for those operations. Changing extra columns is the application's responsibility.

## Serializable projections

- Embed `Media` in a serializable type when you need a data projection rather than another ORM model:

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

- Load the projection with `find_as`, change fields, then call `save_as`. Conversions and maintenance preserve custom fields.
- Implement [`HasMedia`](../basic-usage/preparing-your-model.md) on the owner for model-specific definitions. Owner references accept integer or string/UUID keys.
