---
title: Changelog
weight: 6
---

- Version 0.1.2 registers embedded browser assets with Laravel's native asset routing and application overrides. Upload and discard handlers are public for application-owned routes and URL generation.
- Version 0.1.1 adds native fakeable streaming URL ingestion and async downloader overrides, leaves database driver selection to the application, and watches embedded migrations for rebuilds. It includes API changes under the patch-only release policy. See [upgrading](upgrading.md) for the changed downloader constructor and database features.
- Version 0.1 includes media collections, storage, conversions, responsive images, downloads, temporary uploads and maintenance commands.
- See the [changelog on GitHub](https://github.com/spatie/laravel-medialibrary-rust/blob/main/CHANGELOG.md).
