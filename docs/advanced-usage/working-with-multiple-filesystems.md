---
title: Working with multiple filesystems
weight: 1
---

- Configure named disks through `config.filesystems`. The library resolves them with `laravel::storage::disk`:

```rust
let media = library.add_media(&your_model, &path_to_file)?
    .storing_conversions_on_disk("conversions")
    .to_media_collection("images", Some("public")).await?;
assert_eq!(media.disk, "public");
assert_eq!(media.conversions_disk, "conversions");
```

```rust
library.config.disk = "public".into();
library.config.conversions_disk = Some("conversions".into());
```

- Adder settings override collection settings, which override global defaults. Without a derivative disk, conversions stay on the original's disk.
- Enable the framework's S3 feature and configure its backend for object storage. Configure credentials in the app and qualify cloud behavior separately; examples and integration tests use local disks.
