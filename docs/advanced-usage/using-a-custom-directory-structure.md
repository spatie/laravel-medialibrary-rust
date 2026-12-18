---
title: Using a custom directory structure
weight: 5
---

By default, each media item is stored under a directory named after its ID. Originals and every derivative attempt also get their own unique key inside that directory:

```text
1/{uuid}/photo.jpg
1/conversions/{attempt-uuid}/photo-thumb.jpg
1/responsive-images/{uuid}-320x200.jpg
2/{uuid}/photo.jpg
```

Because every file gets its own key, two files with the same name never overwrite each other.

## Writing a custom `PathGenerator`

To change this directory layout, implement `PathGenerator`:

```rust
use spatie_medialibrary::{Media, PathGenerator};

struct UuidPaths;

impl PathGenerator for UuidPaths {
    fn directory(&self, media: &Media) -> String {
        format!("media/{}", media.uuid)
    }
}
```

Register it with `library.path_generator(UuidPaths)`. By default, conversions go to a `conversions` subdirectory and responsive images to a `responsive-images` subdirectory of `directory`. Override `conversions_directory` and `responsive_directory` to change them. Return relative paths that are unique to each media item.

### Model-specific paths

There is no separate registry of per-model generators. Read `media.owner.kind` inside your generator to choose paths by model kind.

### Registering a generator

Construct and register the generator when you set up the library. Pass any application dependencies through its fields.

If you only want a shared prefix, you don't need a custom generator. Use `DefaultPathGenerator { prefix: "media".into() }` instead.

Changing the generator does not move existing files. Their saved paths remain in use.

PHP-table models work differently. They derive paths from the current strategy instead of persisting them. Originals have no UUID subdirectory and conversions have no attempt UUID. Use the PHP application's prefix and custom generator on both sides. Changing it requires moving the existing files. See [existing media tables](../installation-setup.md#existing-media-tables).

For dynamically constructed disks or a per-disk folder prefix chosen at runtime, combine `PathGenerator` with a [`DiskProvider`](working-with-multiple-filesystems.md#resolving-disks-at-runtime).
