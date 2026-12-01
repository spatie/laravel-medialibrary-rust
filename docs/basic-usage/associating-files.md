---
title: Associating files
weight: 2
---

```rust
let owner = article.media_owner()?;
let media = library.add_media(&owner, &path_to_file)?
    .to_media_collection("images", None).await?;
assert!(!path_to_file.exists());
```

- Local sources are deleted only after commit. Use `preserving_original()` or `copy_media` to keep them:

```rust
library.copy_media(&your_model, &path_to_file)?
    .to_media_collection("images", None).await?;
assert!(path_to_file.exists());
```

- Read from a named disk:

```rust
laravel::storage::disk("public")?.put("incoming/photo.png", std::fs::read(&path_to_file)?).await?;
library.add_media_from_disk(&your_model, "public", "incoming/photo.png").await?
    .to_media_collection("images", None).await?;
```

- Use `add_media_from_url(owner, url).await?` for HTTP input. Enforce an application SSRF policy for untrusted URLs.
- Pass `&laravel::http::UploadedFile` to `add_media_from_upload` for multipart input.
- Configure [collection validation](../working-with-media-collections/defining-media-collections.md). See the [adding files API](../api/adding-files.md) for all sources.
