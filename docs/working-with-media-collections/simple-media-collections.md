---
title: Simple media collections
weight: 1
---

- Collection names group files for a persisted owner. Unregistered names are allowed:

```rust
library.add_media_from_string(&your_model, "document")
    .to_media_collection("documents", None).await?;
let documents = library.get_media(&your_model, "documents").await?;
assert_eq!(documents.len(), 1);
```

```rust
let first = library.get_first_media(&your_model, "images").await?.unwrap();
library.clear_media_collection_except(&your_model, "images", &[first.id]).await?;
library.clear_media_collection(&your_model, "images").await?;
```

- Clearing removes rows and queues file-cleanup jobs. [Define rules](defining-media-collections.md) for validation, disks, retention and conversions.
