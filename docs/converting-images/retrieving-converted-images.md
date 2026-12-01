---
title: Retrieving converted images
weight: 2
---

```rust
let url = library.get_url(&media, "thumb").await?;
let (disk, key) = library.get_path(&media, "thumb")?;
let fallback = library.get_available_url(&media, &["preview", "thumb"]).await?;
```

- Reload media with `find(id).await?` after the worker commits, then check `has_generated_conversion(name)`. Missing conversions return an error:

```rust
let first_url = library.get_first_media_url(&your_model, "images", "thumb").await?;
let first_key = library.get_first_media_path(&your_model, "images", "thumb").await?;
```

- `get_path` returns a disk and key. The first-path helper returns only the key, or the collection fallback.
- Temporary URLs require native disk signing support and a Unix expiry timestamp.
