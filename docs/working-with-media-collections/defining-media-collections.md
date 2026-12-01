---
title: Defining media collections
weight: 2
---

- Return definitions from `HasMedia::media_collections` and register the model, or register directly against its morph name:

```rust
let photos = Collection::new("photos")
    .use_disk("public")
    .store_conversions_on_disk("conversions")
    .accepts_mime_types(["image/png"])
    .conversion(Conversion::new("preview").width(80).non_queued().non_optimized());
library.register_collection(&your_model.kind, photos);
let media = library.add_media(&your_model, &path_to_file)?
    .to_media_collection("photos", None).await?;
assert_eq!(media.conversions_disk, "conversions");
```

- Use `accepts_file` for a `FileInfo` predicate. MIME is detected from bytes, not upload headers. Rejection leaves the source intact.

```rust
library.register_collection(&your_model.kind, Collection::new("avatar").single_file());
library.add_media_from_string(&your_model, "first").to_media_collection("avatar", None).await?;
library.add_media_from_string(&your_model, "second").to_media_collection("avatar", None).await?;
assert_eq!(library.get_media(&your_model, "avatar").await?.len(), 1);
```

- Use `only_keep_latest(NonZeroUsize)` for larger retention limits. Superseded rows disappear transactionally; file cleanup runs through the worker.
- Retry failed concurrent writes explicitly. The package does not retry application transactions:

```rust
let avatars = Collection::new("empty-avatars")
    .use_fallback_url("", "/images/anonymous.png")
    .use_fallback_path("", "images/anonymous.png");
library.register_collection(&your_model.kind, avatars);
assert_eq!(library.get_first_media_url(&your_model, "empty-avatars", "").await?, "/images/anonymous.png");
```

- Fallbacks are per conversion; `""` means original. Without a fallback, these methods return an empty string.
- Use `registered_collections(owner)` to list definitions.
- Use `with_responsive_images()` to queue original responsive variants.
