---
title: Preparing your model
weight: 1
---

To associate media with a model, implement the `HasMedia` trait on a native `laravel::model::Model`. Create the model's table through a migration in your application:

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

Both methods are optional. Implement them when you want to define collections or conversions for the model.

To attach files, load a persisted model with its query builder and get its owner reference with `media_owner()`. It derives the primary key and morph name from the model metadata. Integer and string keys stay distinct, so `1` and `"1"` are different owners.

```rust
let article = Article::query().find(article.id).await?.unwrap();
library.register_model(&article)?;
let owner = article.media_owner()?;
let media = library.add_media_from_bytes(&owner, "photo.png", std::fs::read(&path_to_file)?)
    .to_media_collection("photos", None).await?;
assert!(media.has_generated_conversion("thumb"));
```

Calling `register_model` makes the model's own collections and conversions available to the library. Register the current model instance in every process that ingests or regenerates media for it. Your definitions receive the media, so they can inspect its metadata.

Queued conversions carry the resolved conversion in their payload. Workers do not rebuild the owner model.

## Owner deletion

Deleting an owner does not remove its media by itself. To clean up, add `#[model(hooks)]` to your model and implement `Hooks::deleting` so it calls `laravel::resolve::<MediaLibrary>().await?.delete_owner(&self.media_owner()?, false).await?`.

Wrap the owner deletion in `db::transaction(async |_| { ... }).await` so the owner and its media rows roll back together. Bulk query deletion skips model hooks, so it does not clean up media.

Framework 0.1.0 has no native soft deletes. If your app archives models in its own way, do not call `delete_owner` when archiving. Passing `true` as the second argument preserves the media when you hard delete an owner on purpose.
