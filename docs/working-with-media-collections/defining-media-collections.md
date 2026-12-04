---
title: Defining media collections
weight: 2
---

A media collection can do more than [group files by name](simple-media-collections.md). By defining a collection, you can configure validation rules, dedicated disks, fallbacks, size limits and conversions for it.

Return your definitions from `HasMedia::media_collections` on [your prepared model](../basic-usage/preparing-your-model.md) and register the model. You can also register a collection directly against the owner's morph name:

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

This collection stores its originals on the `public` disk and its conversions on the `conversions` disk. It only accepts PNG files and generates a `preview` conversion for every file you add to it.

## Only allowing certain files in a collection

`accepts_mime_types` takes a list of allowed MIME types. If you need more control, pass a predicate to `accepts_file`. It receives a `FileInfo` with the file name, MIME type and size.

The package detects the MIME type from the file's bytes, not from upload headers. When a collection rejects a file, `to_media_collection` returns an `Error::Rejected` and the source file stays where it was.

## Single file collections

If a collection should only ever hold one file, like a user's avatar, call `single_file()`:

```rust
library.register_collection(&your_model.kind, Collection::new("avatar").single_file());
library.add_media_from_string(&your_model, "first").to_media_collection("avatar", None).await?;
library.add_media_from_string(&your_model, "second").to_media_collection("avatar", None).await?;
assert_eq!(library.get_media(&your_model, "avatar").await?.len(), 1);
```

When you add a second file, the first one is removed after the new one is saved.

## Limited file collections

To keep more than one file, use `only_keep_latest(NonZeroUsize)`. Once the collection goes over that limit, the oldest items are removed. Their rows disappear in the same transaction as the new file is added, and a worker cleans up their files.

The package does not retry application transactions. If a write fails because another process changed the same media at the same time, retry it yourself.

## Defining a fallback URL or path

When a collection is empty, `get_first_media_url` and `get_first_media_path` return an empty string. You can configure a fallback with `use_fallback_url` and `use_fallback_path`:

```rust
let avatars = Collection::new("empty-avatars")
    .use_fallback_url("", "/images/anonymous.png")
    .use_fallback_path("", "images/anonymous.png");
library.register_collection(&your_model.kind, avatars);
assert_eq!(library.get_first_media_url(&your_model, "empty-avatars", "").await?, "/images/anonymous.png");
```

The first argument is the conversion name, and `""` means the original. A conversion without its own fallback uses the fallback for the original.

## Getting registered media collections

Use `registered_collections(owner)` to list the collections registered for an owner's model type.

## Generating responsive images

To generate responsive variants of the original for every file added to a collection, chain `with_responsive_images()`. These variants are queued by default.
