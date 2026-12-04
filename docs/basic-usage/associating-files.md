---
title: Associating files
weight: 2
---

You can associate a file with a model like this:

```rust
let owner = article.media_owner()?;
let media = library.add_media(&owner, &path_to_file)?
    .to_media_collection("images", None).await?;
assert!(!path_to_file.exists());
```

The file is now associated with the article and stored on the configured disk. The original file at `path_to_file` is deleted, but only after the database transaction commits.

If you want to keep the original file in place, chain `preserving_original()` or use `copy_media` instead:

```rust
library.copy_media(&your_model, &path_to_file)?
    .to_media_collection("images", None).await?;
assert!(path_to_file.exists());
```

If a file already lives on one of your storage disks, add it with `add_media_from_disk`. You pass the disk name first, then the key on that disk:

```rust
laravel::storage::disk("public")?.put("incoming/photo.png", std::fs::read(&path_to_file)?).await?;
library.add_media_from_disk(&your_model, "public", "incoming/photo.png").await?
    .to_media_collection("images", None).await?;
```

Just like `add_media`, `add_media_from_disk` deletes the source file on that disk after commit unless you chain `preserving_original()`.

You can also add a remote file with `add_media_from_url(owner, url).await?`. The package fetches whatever URL you pass, so enforce your own SSRF policy before you hand it a URL from an untrusted source.

For multipart uploads, pass a `&laravel::http::UploadedFile` to `add_media_from_upload`.

## Validating uploads

You can restrict what a collection accepts by [defining collection validation](../working-with-media-collections/defining-media-collections.md). The [adding files API](../api/adding-files.md) lists every source you can add media from.
