# Changelog

All notable changes to `spatie-laravel-medialibrary` will be documented in this file.

## Unreleased

- Allow `laravel-rust` 0.1.4 and later compatible patches, and require `spatie-laravel-package-tools` 0.1.3, so applications on Laravel Rust 0.1.4 can use the package without conflicting framework pins.

## 0.1.2

- Serve embedded browser assets through Laravel's native asset routing, with hash-versioned URLs and application overrides in `public/vendor/media-library/`.
- Export upload and discard handlers for application-owned routes and handler-based URL generation.

## 0.1.1

- Stream URL ingestion through a reusable Laravel HTTP client, with native HTTP fakes and tracing, bounded temporary-file storage and a total download timeout.
- Add an async `Downloader::fetch` override while retaining synchronous custom downloaders and stream overrides. Construct the built-in downloader with `HttpDownloader::default()`.
- Let applications select their database backend instead of forcing SQLite.
- Rebuild embedded migrations when migration files are added, changed or renamed.

## 0.1.0

- Add session-bound temporary uploads, replaceable native upload models, validation, attach/sync, pruning and browser upload/collection components.
- Correct Crop and Max resizing, add FillMax, and match fit rounding and canvas positioning in both image processors.
- Preserve public media UUIDs when moving files, including during temporary-upload attachment.
- Rename the Cargo package while keeping the `spatie_medialibrary` library name.
- Register package resources through `service_provider()` and package tools.
- Initial development: media collections, file storage, image conversions, responsive images, downloads and maintenance commands.
