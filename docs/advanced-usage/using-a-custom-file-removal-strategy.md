---
title: Using a custom file removal strategy
weight: 5
---

- `ExactFileRemover` deletes saved original, conversion and responsive keys through native disks. It never recursively deletes a shared directory.
- File removal runs in the worker after database deletion. Implement `FileRemover` to extend cleanup:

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

- Register the same strategy in workers. Removal must be retry-safe; a disk error can trigger another attempt after partial deletion.
