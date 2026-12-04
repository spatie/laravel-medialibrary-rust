---
title: Introduction
weight: 1
---

This package associates files of any kind with your application's models through a fluent API. It also ships form components for uploading files and editing media collections.

Once you've completed the [application setup](installation-setup.md), you can derive the owner of a persisted model with `HasMedia::media_owner` and add a file to it like this:

```rust
let owner = article.media_owner()?;
let media = library.add_media(&owner, &path_to_file)?
    .preserving_original()
    .to_media_collection("images", None).await?;
let url = library.get_url(&media, "").await?;
```

The file is now stored in the `images` collection. Because of `preserving_original()`, the source file stays where it was. `get_url` returns the URL of the original, because the conversion name is empty.

You can define collections and conversions on your [ORM models](basic-usage/preparing-your-model.md), or register the definitions directly on a library.

Files are stored on the application's named disks. Conversions and file cleanup run on the native queue worker, so make sure it is running.

Need uploads in a form? The package offers [temporary uploads and form components](temporary-uploads.md) for session-bound uploads, validation and editing collections.

Before you deploy, read the [requirements](requirements.md) and the [delivery guarantees](storage-and-delivery.md).
