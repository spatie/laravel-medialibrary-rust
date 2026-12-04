---
title: Using a custom file removal strategy
weight: 5
---

When you delete a media item, the default `ExactFileRemover` deletes the saved original, conversion and responsive image keys through native disks. It never recursively deletes a shared directory, so it also works when a custom directory structure groups many files into shared folders.

File removal runs in the worker after the database row has been deleted.

## Writing your own `FileRemover`

If you need to clean up more than the saved keys, implement `FileRemover` and register it with `library.file_remover(...)`. This example deletes a sidecar metadata file and then hands over to `ExactFileRemover`:

```rust
use futures_util::future::BoxFuture;
use spatie_medialibrary::{ExactFileRemover, FileRemover, Media, Result};

struct SidecarRemover;
impl FileRemover for SidecarRemover {
    fn remove<'a>(&'a self, media: &'a Media) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            laravel::storage::disk(&media.disk)?.delete(&format!("{}.metadata", media.original_path)).await?;
            ExactFileRemover.remove(media).await
        })
    }
}
library.file_remover(SidecarRemover);
```

Register the same strategy in your workers, because that's where removal runs. Make removal retry-safe. A disk error can trigger another attempt after some files were already deleted.
