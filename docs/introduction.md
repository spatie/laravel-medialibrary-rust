---
title: Introduction
weight: 1
---

- Complete [application setup](installation-setup.md), derive a persisted model's owner with `HasMedia::media_owner`, then add a file:

```rust
let owner = article.media_owner()?;
let media = library.add_media(&owner, &path_to_file)?
    .preserving_original()
    .to_media_collection("images", None).await?;
let url = library.get_url(&media, "").await?;
```

- Define collections and conversions on [ORM models](basic-usage/preparing-your-model.md), or register definitions directly on a library.
- Run the native queue worker for conversions and file cleanup. Files use the application's named disks.
- Add [temporary uploads and form components](temporary-uploads.md) for session-bound upload, validation and collection editing.
- Read [requirements](requirements.md) and [delivery guarantees](storage-and-delivery.md) before deploying.
