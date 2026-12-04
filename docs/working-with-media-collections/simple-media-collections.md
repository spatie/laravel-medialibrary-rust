---
title: Simple media collections
weight: 1
---

When a model holds different kinds of files, you can group them into separate collections. A collection name groups files for a persisted owner. You don't need to register a name before you use it:

```rust
library.add_media_from_string(&your_model, "document")
    .to_media_collection("documents", None).await?;
let documents = library.get_media(&your_model, "documents").await?;
assert_eq!(documents.len(), 1);
```

A collection can have any name you like. Unlike the PHP package, there is no implicit `default` collection, so you always pass a name.

To delete every file in a collection, call `clear_media_collection`. To delete everything except one or more items, use `clear_media_collection_except`:

```rust
let first = library.get_first_media(&your_model, "images").await?.unwrap();
library.clear_media_collection_except(&your_model, "images", &[first.id]).await?;
library.clear_media_collection(&your_model, "images").await?;
```

Clearing a collection removes the rows and queues jobs that clean up the files. If you want validation, disks, retention or conversions for a collection, [define its rules](defining-media-collections.md).
