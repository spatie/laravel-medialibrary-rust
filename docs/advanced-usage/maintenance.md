---
title: Maintenance and workers
weight: 20
---

- Run the commands registered by `service_provider()` in the application's binary, with its database, disks and configured `MediaLibrary`.
- The optional `runtime` feature builds a minimal native application executable.

## Clear and regenerate

```sh
your-app media-library:clear Article photos --ids=2,5 --force
your-app media-library:regenerate Article photos --only=thumb --only-missing --queue-all --force
```

- Select records with optional model-kind and collection positionals, `--ids`, `--starting-from-id` and `--exclude-starting-id`. Iteration uses keyset pages.
- Regeneration runs inline unless `--queue-all` is present. Register current definitions in the command's library; model-specific registrations need persisted owner instances:

```rust
let regenerated = library.regenerate(id, &["thumb"], true).await?;
assert!(regenerated.has_generated_conversion("thumb"));
```

- `--only-missing` checks files on the persisted conversions disk, not just metadata. Existing conversion files are preserved; missing responsive variants are repaired when enabled on the definition.
- `--with-responsive-images` also regenerates responsive variants of the original, respecting `--only-missing` and `--queue-all`.
- Successful replacements remove the previous files after commit. Rollback keeps the previous files and metadata. Turning responsive output off removes that conversion's previous responsive files and placeholder.
- There is no owner-orphan inference or rate-limit adapter. Register the current model-specific definitions before running maintenance.

## Remove deprecated conversions

```sh
your-app media-library:clean --deprecated-conversions --dry-run --force
```

- Register all current definitions first; an unregistered conversion is treated as deprecated.
- Review the dry-run output before removing `--dry-run`. Cleanup removes obsolete conversion metadata, responsive variants and placeholders, then deletes exact files after commit. Originals and original responsive variants remain.

## Clean safely

```sh
your-app media-library:clean public --exclusive-prefix=media --dry-run --force
```

- For a file sweep, supply the disk and exclusive prefix instead of `--deprecated-conversions`. Stop all writers and workers before scanning.
- All saved references on the disk protect files, regardless of model or collection. Review dry-run output before removing `--dry-run`.
- Sweep only a package-owned prefix. Interrupted or contended writes can leave unreferenced files even though successful replacements clean up after commit.
- Production maintenance requires `--force`. Commands fail on errors; there is no interactive confirmation.

<a id="run-the-durable-worker"></a>

## Run the native worker

```sh
your-app queue:work --queue=media
your-app queue:work --queue=media --stop-when-empty
```

- The framework owns job serialization, reservations, retries and failure handling. Conversion jobs have three attempts and a five-second backoff; cleanup jobs have five attempts.
- Configure supervision in the application. Read [transaction and retry limits](../storage-and-delivery.md#transactions-and-retries), including the commit-to-dispatch crash window.

## Custom jobs

- Register a native job factory:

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

- `responsive_job(|media_id| YourJob { media_id })` selects the native job for original responsive images. Its handler calls `generate_responsive_images(media_id, "")`. Conversion-responsive variants run inside the conversion job.
- Register the configured library in the container with `with_services(|services| { services.instance(library); })`. Ingestion, console commands and workers must resolve the same configuration.
- A custom job's queue, retry, timeout and middleware options remain native. A job without its own queue uses `Config::queue_name`; `Config::queue_connection` selects the connection. Inline execution uses native `dispatch_sync`.
- Custom handlers own their missing/deleted-media policy. The built-in job skips media that was deleted before execution.
