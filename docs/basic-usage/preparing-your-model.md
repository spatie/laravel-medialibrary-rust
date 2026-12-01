---
title: Preparing your model
weight: 1
---

- Implement `HasMedia` on a native `laravel::model::Model` and create its table through an application migration:

```rust
use laravel::model::model;
use spatie_medialibrary::{Collection, Conversion, HasMedia, Media};

#[model(table = "photos")]
struct Photo { pub id: i64, pub title: String }

impl HasMedia for Photo {
    fn media_collections(&self) -> Vec<Collection> {
        vec![Collection::new("images").accepts_mime_types(["image/png", "image/jpeg"])]
    }
    fn media_conversions(&self, _media: Option<&Media>) -> Vec<Conversion> {
        vec![Conversion::new("thumb").width(160).non_queued()]
    }
}
```

- Load a persisted model with its query builder. `media_owner()` derives the primary key and morph name from model metadata. Integer and string keys stay distinct:

```rust
let article = Article::query().find(article.id).await?.unwrap();
library.register_model(&article)?;
let owner = article.media_owner()?;
let media = library.add_media_from_bytes(&owner, "photo.png", std::fs::read(&path_to_file)?)
    .to_media_collection("photos", None).await?;
assert!(media.has_generated_conversion("thumb"));
```

- Register current model instances in each ingestion and regeneration process for model-specific definitions. Definitions can inspect media metadata.
- Queue payloads carry the resolved conversion; workers do not reconstruct the owner model.

## Owner deletion

- Add `#[model(hooks)]` and implement `Hooks::deleting` to call `laravel::resolve::<MediaLibrary>().await?.delete_owner(&self.media_owner()?, false).await?`.
- Wrap owner deletion in `db::transaction(async |_| { ... }).await` so owner and media rows roll back together. Bulk query deletion bypasses hooks.
- Framework 0.1.0 has no native soft deletes. If your app implements archival behavior, do not call `delete_owner` when archiving. Passing `true` preserves media for an intentional hard deletion.
