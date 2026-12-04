---
title: Changelog
weight: 6
---

All notable changes to the package are documented [on GitHub](https://github.com/spatie/laravel-medialibrary-rust/blob/main/CHANGELOG.md). Here are the highlights of each release.

Version 0.1.5 registers the bundled migrations on both Laravel Rust 0.1 and 0.2 through Package Tools 0.1.6. Laravel 0.1.0 is still supported.

Version 0.1.4 lets you share existing PHP v11 media tables and files through overridable models and repositories. It also adds opt-in public S3 upload visibility. See [existing media tables](installation-setup.md#existing-media-tables) to set this up.

Version 0.1.2 registers the embedded browser assets with Laravel's native asset routing, so your application can override them. The upload and discard handlers are public, so you can mount them on your own routes and generate URLs for them.

Version 0.1.1 adds native, fakeable streaming URL ingestion and async downloader overrides. It leaves the choice of database driver to your application, and it watches the embedded migrations for rebuilds. This release includes API changes under the patch-only release policy. Read [upgrading](upgrading.md) for the changed downloader constructor and database features.

Version 0.1 includes media collections, storage, conversions, responsive images, downloads, temporary uploads and maintenance commands.
