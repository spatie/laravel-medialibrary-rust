---
title: Storage and delivery guarantees
weight: 8
---

## Resource limits

- File, stream, URL and base64 ingestion spool to private temporary files and use native disk streaming writes.
- Byte/string inputs, disk-to-disk ingestion, copy/move and `download` buffer at most the configured per-file limit.
- ZIP sources spool to temporary files before output. ZIP responses use bounded producer queues; metadata and central directories scale with entry count.
- Raster transforms require decoded image memory. Limits are 32,768 pixels per axis, 64 million pixels and 256 MiB decoding allocation. Native output reads stop at 256 MiB plus one byte. These are not OS sandbox or process-wide memory limits.

<a id="paths-urls-and-html"></a>

## Paths, URLs and HTML

- Keys reject traversal, absolute paths, backslashes, colons and control characters. Filename strategies cannot return directories.
- Persisted paths continue to work after changing strategies. Originals include a UUID below the generated directory; derivative attempts have unique keys so rollback ID reuse and stale workers cannot overwrite another file.
- URLs and temporary URLs come from the configured disk. Local/private disks may not support signed URLs. Enable the framework's S3 feature and configure its backend for S3; cloud service behavior is not qualified by these tests.
- The HTTP downloader verifies TLS, uses a 30-second timeout, accepts only HTTP(S) without credentials, and caps bytes. It does not enforce an SSRF allowlist. Supply an application downloader for untrusted URLs.
- HTML output escapes values and rejects event handlers, reserved attributes and inline styles. Placeholder URIs must be base64 raster images. ZIP paths reject traversal.

<a id="transactions-and-retries"></a>

## Transactions and retries

- Media operations use native transactions and nested savepoints. Updates compare revisions; concurrent changes fail with `Error::Conflict` rather than overwriting another result. The worker retries failed jobs; applications must retry their own concurrent operations explicitly.
- Queue dispatch and ordinary event listeners wait for commit and are discarded on rollback. This is not an atomic SQL outbox. A process crash between commit and queue push can lose work. Reconcile or regenerate durable media after a dispatch failure.
- Deleting a media row queues retryable file cleanup. Run `queue:work --queue=media`; files remain until the worker removes them. Owner deletion hooks must run inside the owner's transaction. Native soft deletes are unavailable.
- SQL and disks are not atomic. Rollback and interrupted transforms can leave unreferenced files. Successful replacements clean up previous derivatives after commit; interrupted attempts may still need a sweep. Rename preserves the old original until commit.
- Cleanup deletes exact keys, not shared directories. Stop writers and workers, back up storage, and sweep only a prefix owned exclusively by the package.
- Immediate conversions run after commit. Their failure does not roll back the original; reload its ID before retrying. Deferred scheduling is unsupported and returns an error.

## Handling errors

- Match `Error::NotFound`, `Conflict`, `Invalid`, `Rejected`, `TooBig`, `Conversion` and `Download` for domain failures. These variants survive native transaction boundaries.
- Inspect `std::error::Error::source()` for framework and external-library causes. A native failure that cannot be extracted by value remains inside `Error::Framework`.
- Propagate failures with `?` from native handlers and jobs. Do not retry validation failures or treat after-commit failures as proof of rollback:

```rust
match library.delete_media(i64::MAX).await {
    Err(Error::NotFound(id)) => assert_eq!(id, i64::MAX),
    Err(error) => return Err(error.into()),
    Ok(()) => panic!("the example ID must not exist"),
}
```

<a id="application-integration"></a>

## Application integration

- Register `service_provider()` and use native configuration, disks, ORM, events and workers. Authentication, routing, tenant selection, supervision and mail transport belong to the app.
- Mail attachments refer to native storage descriptors. Framework 0.1.0 has no SMTP, Blade or translation services; the package does not emulate them.
- There is no automatic production-data importer. Back up and migrate rows/files explicitly when changing database or serialized-job schemas.
