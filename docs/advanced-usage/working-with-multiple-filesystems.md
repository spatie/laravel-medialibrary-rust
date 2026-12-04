---
title: Working with multiple filesystems
weight: 1
---

By default, the library stores all files on the disk set in `library.config.disk`, which is `public` unless you change it.

You can store files on any named disk configured through `config.filesystems`. The library resolves them with `laravel::storage::disk`. Pass the disk name as the second argument to `to_media_collection`. To store conversions on a different disk than the original, pass its name to `storing_conversions_on_disk`:

```rust
let media = library.add_media(&your_model, &path_to_file)?
    .storing_conversions_on_disk("conversions")
    .to_media_collection("images", Some("public")).await?;
assert_eq!(media.disk, "public");
assert_eq!(media.conversions_disk, "conversions");
```

## Configuring default disks

If you want every upload to use specific disks without passing them each time, set them on the library config:

```rust
library.config.disk = "public".into();
library.config.conversions_disk = Some("conversions".into());
```

Disk selection follows this order of precedence (highest first):

1. The disk passed to the adder (`to_media_collection` or `storing_conversions_on_disk`)
2. The collection's `use_disk` or `store_conversions_on_disk` setting
3. The global `config.disk` or `config.conversions_disk` default

Without a conversions disk, conversions stay on the same disk as the original.

## Object storage

For object storage, enable the framework's S3 feature and configure its backend. Configure credentials in your app and qualify cloud behavior separately. The examples and integration tests use local disks.
