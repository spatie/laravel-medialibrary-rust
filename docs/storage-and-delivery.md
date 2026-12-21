---
title: Storage and delivery guarantees
weight: 8
---

This page explains how Media Library limits resources, protects paths and HTML, and behaves around transactions and errors. Read it before you deploy.

## Resource limits

File, stream, URL and base64 input is spooled to private temporary files and written with native disk streaming writes.

Byte and string input, disk-to-disk ingestion, copying, moving and `download` buffer at most the configured per-file limit in memory.

ZIP sources are spooled to temporary files before output. ZIP responses use bounded producer queues. Their metadata and central directories grow with the number of entries.

Raster transforms need memory for the decoded image. The limits are 32,768 pixels per axis, 64 million pixels and 256 MiB of decoding allocation. Reads of native tool output stop at 256 MiB plus one byte. These are not OS sandbox limits or process-wide memory limits.

<a id="paths-urls-and-html"></a>

## Paths, URLs and HTML

Storage keys reject traversal, absolute paths, backslashes, colons and control characters. Filename strategies cannot return directories.

Persisted paths keep working after you change strategies. Originals include a UUID below the generated directory. Every derivative attempt gets a unique key, so a reused ID after a rollback or a stale worker can't overwrite another file.

The [PHP table layout](installation-setup.md#existing-media-tables) works differently. It derives paths and uses stable filenames. To share data with PHP, it deliberately gives up snapshot revision checks and attempt-unique keys. Serialize competing writers when you replace these files. Changing strategies doesn't move them automatically. Moves in the PHP layout create new rows and UUIDs, just like PHP's copy-then-delete operation.

URLs and temporary URLs come from the configured disk. Local and private disks may not support signed URLs. For S3, enable the framework's S3 feature and configure its backend. These tests don't qualify the behavior of cloud services.

The HTTP downloader verifies TLS, uses a 30-second timeout, only accepts HTTP(S) URLs without credentials, and caps the number of bytes. It does not enforce an SSRF allowlist. If you accept untrusted URLs, supply your own application downloader.

HTML output escapes values and rejects event handlers, reserved attributes and inline styles. Placeholder URIs must be base64 raster images. ZIP paths reject traversal.

With the PHP layout, HTML output also accepts PHP's base64 SVG placeholder as an image source. It never inserts the SVG as inline markup.

<a id="transactions-and-retries"></a>

## Transactions and retries

Media operations use native transactions and nested savepoints. Updates compare revisions. When something changed concurrently, the update fails with `Error::Conflict` instead of overwriting the other result. A conversion is the exception: when it ends, it reads the media again with a row lock and applies only its own result, so another conversion or a reorder in the meantime doesn't make it fail. When the original, its disks or its manipulations changed in the meantime, the conversion leaves the row unchanged and fails with `Error::Conflict`. The worker retries failed jobs, but your application must retry its own concurrent operations explicitly.

PHP-table conversions use deterministic file paths. A stale conversion may have overwritten a file before detecting a change to the row. A retry regenerates it, but the row lock does not make file writes atomic. Serialize conversions of the same output if readers must never see stale bytes. Renames and deprecated-file cleanup also need coordination with active conversions.

Queue dispatch and ordinary event listeners wait for the commit, and they are discarded on rollback. This is not an atomic SQL outbox. If the process crashes between the commit and the queue push, the work can be lost. After a dispatch failure, reconcile or regenerate the durable media.

Deleting a media row queues a retryable file cleanup. The files stay on disk until a worker started with `queue:work --queue=media` removes them. Owner deletion hooks must run inside the owner's transaction. Native soft deletes are not available.

SQL and disks are not atomic together. A rollback or an interrupted transform can leave unreferenced files behind. Successful replacements clean up previous derivatives after the commit, but interrupted attempts may still need a sweep. A rename keeps the old original until the commit.

Cleanup deletes exact keys, never shared directories. If you sweep files yourself, stop writers and workers first, back up storage, and only sweep a prefix that belongs exclusively to the package.

Immediate conversions run after the commit. If one fails, the original is not rolled back. Reload the media by its ID before retrying. Deferred scheduling is not supported and returns an error.

## Handling errors

For domain failures, match `Error::NotFound`, `Conflict`, `Invalid`, `Rejected`, `TooBig`, `Conversion` and `Download`. These variants survive native transaction boundaries.

For framework and external library causes, inspect `std::error::Error::source()`. A native failure that can't be extracted by value stays inside `Error::Framework`.

Propagate failures with `?` from native handlers and jobs. Don't retry validation failures, and don't treat a failure after the commit as proof of a rollback. Here's how you can handle a missing media item:

```rust
match library.delete_media(i64::MAX).await {
    Err(Error::NotFound(id)) => assert_eq!(id, i64::MAX),
    Err(error) => return Err(error.into()),
    Ok(()) => panic!("the example ID must not exist"),
}
```

<a id="application-integration"></a>

## Application integration

Register `service_provider()` and use the native configuration, disks, ORM, events and workers. Authentication, routing, tenant selection, supervision and mail transport belong to your application.

Mail attachments refer to native storage descriptors. Framework 0.1.0 has no SMTP, Blade or translation services, and the package does not emulate them.

There is no automatic importer for production data. When you change database or serialized-job schemas, back up and migrate your rows and files explicitly.
