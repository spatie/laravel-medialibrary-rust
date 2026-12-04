---
title: Retrieving converted images
weight: 2
---

Pass a conversion name to `get_url`, `get_path` or `get_available_url` to retrieve a converted image:

```rust
let url = library.get_url(&media, "thumb").await?;
let (disk, key) = library.get_path(&media, "thumb")?;
let fallback = library.get_available_url(&media, &["preview", "thumb"]).await?;
```

`get_path` returns the disk name and the key on that disk. `get_available_url` accepts a list of conversion names and returns the URL of the first one that has been generated. If none are ready yet, it falls back to the original file.

You can also fetch the first converted item directly for your model:

```rust
let first_url = library.get_first_media_url(&your_model, "images", "thumb").await?;
let first_key = library.get_first_media_path(&your_model, "images", "thumb").await?;
```

These helpers fall back to the original file when the conversion isn't ready yet. The first-path helper returns only the key, not the disk. When the collection is empty, both helpers return the collection's fallback.

For a temporary URL, call `get_temporary_url(&media, "thumb", expires_at)` with a Unix expiry timestamp. This needs a disk that supports native signing.

## Checking whether a queued conversion is ready

When conversions are queued, the converted file might not exist yet right after upload. Reload the media with `find(id).await?` after the worker commits, then check `has_generated_conversion(name)`.

`get_url` and `get_path` do check this. For a conversion that hasn't been generated, they return an `Error::Conversion` instead of a URL or path.
