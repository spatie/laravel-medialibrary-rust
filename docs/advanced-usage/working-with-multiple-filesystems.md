---
title: Working with multiple filesystems
weight: 1
---

By default, the library stores all files on the disk set in `library.config.disk`, which is `public` unless you change it.

You can store files on any named disk configured through `config.filesystems`. The library resolves them with `laravel::storage::disk`. Pass the disk name as the second argument to `to_media_collection`.

## Storing conversions on a separate disk

To store conversions and responsive images on a different disk than the original, pass its name to `storing_conversions_on_disk`:

```rust
let media = library.add_media(&your_model, &path_to_file)?
    .storing_conversions_on_disk("conversions")
    .to_media_collection("images", Some("public")).await?;
assert_eq!(media.disk, "public");
assert_eq!(media.conversions_disk, "conversions");
```

### Configuring default disks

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

## Resolving disks at runtime

If your application builds disks dynamically per tenant or changes its default disk over time, implement `DiskProvider` and register it on `MediaLibrary`. Each library instance owns its provider, so concurrent applications or requests do not affect one another.

`pin` returns the concrete disk name stored on new records (for both `disk` and `conversions_disk`). `resolve` maps that saved name to a `ResolvedDisk` containing a `laravel::storage::Disk` and an optional path prefix applied consistently to originals, conversions, responsive images, URLs, visibility hooks and queued cleanup.

Keep each pinned name mapped to the same disk and prefix, including after a worker restart. If a tenant moves to another root or prefix, give new uploads a new pinned name and keep the old mapping available for existing media. The default `pin` implementation keeps the supplied name unchanged.

```rust
use futures_util::future::BoxFuture;
use laravel::{config::filesystems::LocalDisk, storage};
use spatie_medialibrary::{DiskProvider, ResolvedDisk};

struct TenantDisks {
    root: std::path::PathBuf,
    active: String,
}

impl DiskProvider for TenantDisks {
    fn pin<'a>(&'a self, name: &'a str) -> BoxFuture<'a, Result<String>> {
        let pinned = if name == "media" { self.active.clone() } else { name.to_owned() };
        Box::pin(async move { Ok(pinned) })
    }

    fn resolve<'a>(&'a self, name: &'a str) -> BoxFuture<'a, Result<ResolvedDisk>> {
        let path = self.root.join(name);
        let prefix = name.to_owned();
        Box::pin(async move {
            let disk = storage::build(LocalDisk::new(path).mount("/tenant").public())?;
            Ok(ResolvedDisk::with_prefix(disk, prefix))
        })
    }
}

library.disk_provider(TenantDisks {
    root: directory.path().join("tenants"),
    active: "acme".into(),
});

let media = library.add_media(&your_model, &path_to_file)?
    .to_media_collection("images", Some("media")).await?;
assert_eq!(media.disk, "acme");
assert_eq!(media.conversions_disk, "acme");

let _response = library.response_async(&media, "", false).await?;
let _attachment = library.attachment_async(&media, "").await?;
```

When a `DiskProvider` is configured, use `response_async` and `attachment_async` instead of the synchronous `response` and `attachment` methods so file responses and mail attachments resolve through the same provider.

Local disks built with `storage::build` cannot generate application URLs through a named mount. Register a [custom URL generator](generating-custom-urls.md) when you need URLs for those disks, or resolve a configured named disk with `storage::disk`. File responses and attachments can use dynamically built disks directly.

### Sharing disks with a PHP application

The provider uses the existing `disk` and `conversions_disk` columns. It adds no columns to PHP media tables. Paths remain relative to the resolved disk and prefix. Configure the PHP application's filesystem with those saved disk names and the same effective roots, including any provider prefix. Keep path generators and file namers aligned on both sides as described in [existing media tables](../installation-setup.md#existing-media-tables).

Custom URL generators and visibility hooks receive the pinned disk name and a path with the provider prefix already applied. Custom file removers remain in control of deletion and must resolve these saved disk names themselves. Register the provider on the worker's `MediaLibrary` too, alongside any custom media model, repository or job types.
