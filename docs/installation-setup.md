---
title: Installation and setup
weight: 4
---

Media Library can be installed via Cargo. You need Rust 1.99+ and `laravel-rust >=0.3.0, <1.0`. Version 0.1.8 uses Laravel Rust 0.3's concrete database types; applications staying on Laravel Rust 0.1 or 0.2 must use Media Library 0.1.7 or earlier. Existing media records need no migration.

Add the crates.io dependency to your application:

```toml
[dependencies]
laravel = { package = "laravel-rust", version = ">=0.3.0, <1.0", features = ["database-sqlite"] }
spatie-laravel-medialibrary = "0.1.13"
```

The package enables Laravel's backend-neutral `database` feature. You select the driver yourself with `database-sqlite`, `database-postgres` or `database-mysql` on your application's Laravel dependency. SQLite is only an example above, not a package requirement.

You don't need a workspace-root patch for the image crates. Media Library depends on `spatie-image-optimizer` 1.0.1 from crates.io, and `spatie-image` brings its own crates.io copy of the optimizer.

## Registering the service provider

Register `service_provider()` through `with_providers`. Package Tools then registers the media migrations, the library singleton, the defaults, the embedded browser assets and the maintenance commands.

Version 0.1.13 requires Package Tools 0.1.10. The provider returns `Package<spatie_medialibrary::Config>` so Laravel Rust 0.4 retains it alongside other nested packages. Update explicit `Package` type annotations to include that marker; `.without_migrations()` remains available.

Next, configure the application's database and named disks:

```rust
use laravel::{Application, config::{database::ConnectionConfig, filesystems::LocalDisk}};
use spatie_medialibrary::service_provider;

let app = Application::configure()
    .with_providers(|providers| { providers.add(service_provider()); })
    .with_config(|config, _| {
        config.database.default = "primary".into();
        config.database.add_connection("primary", ConnectionConfig::new("sqlite://storage/app.sqlite?mode=rwc"));
        config.filesystems.add_disk("public", LocalDisk::new("storage/media").mount("/media").public());
    })
    .create();
```

## Preparing the database

Run the application's `migrate --force` command before you add any media. The package creates the `media` and `temporary_uploads` tables.

The migrations ship in the crate and run alongside your application's migrations. Unlike PHP, you don't copy or publish package migrations into your application. The package build script watches the migration directory, so adding, editing or renaming a migration file triggers a rebuild.

If your application owns the schema, register `service_provider().without_migrations()`. This skips all bundled migrations, including future additions, while keeping the commands, assets and services. Auto-registration stays enabled by default.

When you opt out, your application must supply any missing tables and columns. Opting out does not validate or upgrade the schema. An existing PHP `media` table does not mean that `temporary_uploads` exists.

If you use the framework's database queue, install its `jobs` and `failed_jobs` migrations too. You can find an example in the [tested application migrations](https://github.com/spatie/laravel-medialibrary-rust/tree/main/tests/support/migrations).

## Using the library

Async I/O methods must be called within an HTTP handler, console command, job or `app.scope(async || { ... }).await`. Here's an example that stores a string and downloads it again:

```rust
let media = library.add_media_from_string(&your_model, "hello")
    .to_media_collection("documents", None).await?;
assert_eq!(library.download(&media, "").await?.bytes, b"hello");
```

Resolve `MediaLibrary` from the application container to share its configuration. You can set its `Config` section in `with_config`, or register a configured instance when you need custom strategies and definitions. HTTP handlers, workers and maintenance commands must all use the same configuration.

By default, files go to the `public` disk, the input limit is 10 MiB, conversions are queued on the `media` queue, and responsive images get tiny placeholders. Set `Config::conversions_disk` if you want derivatives on a separate disk.

## Environment

The provider reads environment variables through the native `Env` parser. Invalid typed values make application startup fail.

These variables are available:

- `MEDIA_DISK` selects a configured native disk for originals. The optional `MEDIA_CONVERSIONS_DISK` does the same for derivatives.
- `MEDIA_MAX_FILE_SIZE` sets the input limit in bytes.
- `MEDIA_QUEUE_CONNECTION` selects a native queue connection. When it is absent, the application's default connection is used.
- `MEDIA_QUEUE` sets the queue name. It defaults to `media`.
- `QUEUE_CONVERSIONS_BY_DEFAULT` defaults to `true`. Explicit `queued()` and `non_queued()` definitions take precedence.
- `MEDIA_VERSION_URLS` defaults to `false`.
- `MEDIA_TINY_PLACEHOLDERS` defaults to `true`.
- `MEDIA_TEMPORARY_URL_DEFAULT_LIFETIME` sets the lifetime of temporary responsive image URLs in minutes. It defaults to `5`.

You can override the environment defaults in your application configuration:

```rust
use laravel::Application;

let app = Application::configure()
    .with_providers(|providers| { providers.add(service_provider()); })
    .with_config(|config, _| {
        let mut media = config.section::<Config>().clone();
        media.queue_name = "images".into();
        media.queue_connection = Some("database".into());
        config.set(media);
    })
    .create();
```

To use custom strategies and definitions, configure them on a mutable library and register it through `with_services`. Registration methods return `&mut Self`, and fallible registrations return `Result<&mut Self>`, so you can chain them:

```rust
library.path_generator(DefaultPathGenerator { prefix: "media".into() })
    .file_namer(DefaultFileNamer)
    .register_model(&article)?
    .register_collection(&your_model.kind, Collection::new("documents"));
```

To replace the media model or the jobs, read [custom models](advanced-usage/using-your-own-model.md) and [custom jobs](advanced-usage/maintenance.md#custom-jobs).

## Setting up a queue

Conversion and cleanup jobs are serialized onto a queue, so run a worker with `queue:work --queue=media`.

Immediate conversions run after the current transaction commits. Deferred scheduling is not supported and is rejected. Read [maintenance](advanced-usage/maintenance.md) and the [delivery guarantees](storage-and-delivery.md) for more details.

<a id="existing-media-tables"></a>

## Existing media tables

Already have a database and disk written by PHP's medialibrary v11? You can share them by selecting the PHP column layout on the library:

```rust
use spatie_medialibrary::{MediaLibrary, PhpMediaRecord};

let mut library = MediaLibrary::new();
library.use_php_media_model::<PhpMediaRecord>()?;
```

Register this instance with `with_services(|services| { services.instance(library); })` so HTTP requests, workers and maintenance commands all use it. Register `service_provider().without_migrations()` as well, so the snapshot-schema migration doesn't run against the existing PHP table. A PHP media table doesn't include the `temporary_uploads`, `jobs` and `failed_jobs` tables, so add the ones you need through your application migrations.

`PhpMediaRecord` uses integer `model_id` values. If your table was created with `uuidMorphs` or uses string keys, select `PhpStringMediaRecord` instead. Use the exact PHP morph alias or class name in `ModelRef::new`, or override `HasMedia::media_owner`. The owner type is never inferred from a Rust type name that happens to match the PHP one.

Point identically named Laravel disks at the same roots or buckets. The files use these paths:

- Originals: `{prefix}/{id}/{file_name}`
- Conversions: `{prefix}/{id}/conversions/{stem}-{conversion}.{extension}`
- Responsive images: `{prefix}/{id}/responsive-images/{stem}___{conversion}_{width}_{height}.{extension}`

An empty prefix adds no directory. Responsive metadata for the original uses the key `media_library_original` on disk, and `""` in Rust's media methods.

Register the same conversion names, formats, `keep_original_format` settings and model-specific definitions as the PHP app. PHP's conversion flags don't store extensions. Conversions without a registered definition use PHP's default `jpg` extension, so non-JPEG conversions need their definitions. If the PHP app uses a custom path generator or file namer, mirror it with a [path](advanced-usage/using-a-custom-directory-structure.md) or [naming](advanced-usage/naming-files.md) strategy.

The adapter writes PHP's individual columns, its boolean conversion flags and its `urls`/`base64svg` responsive metadata. It doesn't need `data`, `revision`, `owner_kind` or a JSON-encoded owner ID. Empty `manipulations`, `custom_properties`, `generated_conversions` and `responsive_images` are written as `[]`, like PHP's array casts. Reads treat an empty `[]` in these columns as an empty object, so rows written by either runtime can be copied, moved and given custom properties. Null values in the legacy UUID, MIME, conversion disk, order and timestamp columns are accepted. New rows receive UUIDs and timestamps.

Updates leave extra application columns untouched. If you need defaults, hooks, scopes or a custom table, use [your own model](advanced-usage/using-your-own-model.md). Updates on the PHP layout use last-write-wins instead of snapshot revisions. Conversions, responsive images and `set_new_order` read the row again with a row lock on MySQL and PostgreSQL, and change only their own fields, so they keep what another worker or request changed in the meantime. On SQLite, writers already run one at a time. PHP paths are derived when they are read, so changing a path strategy changes where existing files are looked up. Coordinate your writers when you regenerate or rename files.

Existing PHP manipulations are preserved when rows are saved or copied. Width, height, greyscale, blur, brightness, contrast, gamma and quarter-turn rotations can also be regenerated. Any other stored operation returns an explicit error on regeneration, instead of silently changing the image. Rust-only manipulations that can't be encoded as PHP operations are rejected on insertion. Put those operations in your Rust conversion definition instead.

PHP and Rust jobs have different payloads. Use separate worker queues, and share only media rows and files, not serialized jobs. Back up the database and disk before you enable a second writer.

<a id="setting-up-optimization-tools"></a>

## Setting up optimization tools

Media Library uses native optimizers to optimize converted images. Install them separately, or call `non_optimized()` on a conversion to skip optimization.

For advanced filters and animated images, install ImageMagick 7. PDFs need Poppler, and videos need FFmpeg. See the [requirements](requirements.md) for details.
