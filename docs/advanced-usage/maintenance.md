---
title: Maintenance and workers
weight: 20
---

Media Library ships with three console commands for clearing, regenerating and cleaning up media: `media-library:clear`, `media-library:regenerate` and `media-library:clean`. `service_provider()` registers them. Run them in your application's binary, so they use its database, disks and configured `MediaLibrary`. The optional `runtime` feature builds a minimal native application executable.

## Clearing and regenerating media

To delete media, use `media-library:clear`. To regenerate conversions, use `media-library:regenerate`:

```sh
your-app media-library:clear Article photos --ids=2,5 --force
your-app media-library:regenerate Article photos --only=thumb --only-missing --queue-all --force
```

Both commands take the same selection arguments:

- an optional model kind and collection name as positional arguments
- `--ids`: a comma-separated list of media IDs
- `--starting-from-id`: only process media from this ID on
- `--exclude-starting-id` (or `-X`): leave out the starting ID itself

The commands walk through the media table in keyset pages.

Regeneration runs inline unless you pass `--queue-all`. The command uses the definitions registered in its library, so register your current definitions there. Model-specific registrations need persisted owner instances. You can also regenerate a single media item from code:

```rust
let regenerated = library.regenerate(id, &["thumb"], true).await?;
assert!(regenerated.has_generated_conversion("thumb"));
```

The regenerate command accepts these options:

- `--only`: only regenerate the given conversions, comma separated
- `--only-missing`: skip conversions whose files exist. This checks the files on the persisted conversions disk, not just the metadata. Existing conversion files are preserved, and missing responsive variants are repaired when the definition enables them.
- `--with-responsive-images`: also regenerate the responsive variants of the original. This respects `--only-missing` and `--queue-all`.
- `--queue-all`: dispatch jobs instead of running inline
- `--force`: required in production

When a replacement succeeds, the previous files are removed after commit. A rollback keeps the previous files and metadata. If you turn responsive output off for a conversion, its previous responsive files and placeholder are removed.

Unlike the PHP package, there is no owner-orphan inference and no rate-limit adapter. Register the current model-specific definitions before you run maintenance.

## Cleaning deprecated conversions

When you remove a conversion definition, run `media-library:clean` with `--deprecated-conversions`. Preview what will be removed by passing `--dry-run`:

```sh
your-app media-library:clean --deprecated-conversions --dry-run --force
```

Register all current definitions first. A conversion that isn't registered is treated as deprecated. This mode does not take a model, collection or disk filter.

Review the dry-run output before you run the command without `--dry-run`. Cleanup removes the obsolete conversion metadata, responsive variants and placeholders, then deletes those exact files after commit. Originals and the responsive variants of originals stay.

## Cleaning unreferenced files

To sweep files that no media record references, pass a disk and an exclusive prefix instead of `--deprecated-conversions`:

```sh
your-app media-library:clean public --exclusive-prefix=media --dry-run --force
```

Stop all writers and workers before you scan. Every saved reference on the disk protects its file, regardless of model or collection. Review the dry-run output before you run the command without `--dry-run`.

Only sweep a prefix the package owns. Interrupted or contended writes can leave unreferenced files behind, even though successful replacements clean up after commit.

### Useful options

- `--dry-run`: list what would be deleted without removing anything
- `--force`: required in production

All three commands fail in production without `--force`, and they fail on errors. There is no interactive confirmation.

<a id="run-the-durable-worker"></a>

## Running the native worker

Queued conversions and cleanup run on the framework's queue worker:

```sh
your-app queue:work --queue=media
your-app queue:work --queue=media --stop-when-empty
```

The framework owns job serialization, reservations, retries and failure handling. Conversion jobs get three attempts with a five-second backoff. Cleanup jobs get five attempts.

Configure supervision in your application. Read the [transaction and retry limits](../storage-and-delivery.md#transactions-and-retries), including the crash window between commit and dispatch.

## Custom jobs

You can replace the built-in conversion job by registering a native job factory:

```rust
use laravel::container::Inject;

#[derive(laravel::queue::Queueable)]
pub struct GenerateConversion {
    pub media_id: i64,
    pub conversion: Conversion,
}

#[laravel::queue::job(name = "app.media.convert", queue = "images", tries = 7)]
impl GenerateConversion {
    async fn handle(self, library: Inject<MediaLibrary>) -> laravel::Result<()> {
        library.perform_conversion(self.media_id, &self.conversion).await?;
        Ok(())
    }
}

library.conversion_job(|media_id, conversion| GenerateConversion { media_id, conversion });
```

To pick the native job for the responsive images of originals, use `responsive_job(|media_id| YourJob { media_id })`. Its handler calls `generate_responsive_images(media_id, "")`. Responsive variants of conversions run inside the conversion job.

Register the configured library in the container with `with_services(|services| { services.instance(library); })`. Ingestion, console commands and workers must all resolve the same configuration.

A custom job keeps its own native queue, retry, timeout and middleware options. A job without its own queue uses `Config::queue_name`, and `Config::queue_connection` selects the connection. Inline execution uses the native `dispatch_sync`.

Custom handlers decide what to do with missing or deleted media. The built-in job skips media that was deleted before it ran.
