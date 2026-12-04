---
title: Upgrading
weight: 5
---

This page describes the changes you need to make when upgrading between versions. You'll find every release in the [changelog](changelog.md).

## From 0.1.0 to 0.1.1

Version 0.1.1 includes API changes under this project's patch-only release policy. Review the following changes before you update.

Set `spatie-laravel-medialibrary = "0.1.1"` and select a database driver on your application's Laravel dependency. The package no longer enables SQLite for every consumer. If your application already enables a driver, you don't need to change its database configuration.

Replace the unit value `HttpDownloader` with `HttpDownloader::default()`. It now owns a reusable Laravel HTTP client for async downloads.

Your existing custom `Downloader::download` and `stream` implementations still work. The trait now requires owned (`'static`) implementations, and it has a default async `fetch` method. Implement `fetch` when you want async network policies that don't block a worker thread.

`add_media_from_url` now honors `laravel::http::client::fake()`. Direct synchronous downloader calls still use their synchronous transport. See [custom downloaders](advanced-usage/using-a-custom-media-downloader.md) for more.

You don't need to migrate the database, stored files or serialized jobs. The hooks for replacing models, naming and jobs are unchanged.

## Earlier development versions

Back up your records and files before upgrading. Schema and serialized-job changes need an explicit migration, so verify representative rows and files before you import production data.

Replace path or Git dependencies with `spatie-laravel-medialibrary = "0.1.0"`, remove the Image Optimizer workspace-root patch, then regenerate `Cargo.lock`. Direct dependencies on `spatie-image` and `spatie-image-optimizer` should also use `0.1.0`.

Library configuration and registration methods return `&mut Self`. `use_media_model` and `register_model` return `Result<&mut Self>`. Existing calls ending in `;` or `?;` still work. You only need to update wrappers or function-pointer types that require `()`. Such a wrapper can call the method and then return `Ok(())`.

Use the returned `Collection`, `Conversion`, `GeneratingProcessor` and `FileAdder` values. Ignoring a consuming builder now produces a warning. Adding a file still requires awaiting `to_media_collection`.

Match domain error variants directly across native transaction boundaries. Deleting missing media returns `Error::NotFound`, and saving invalid metadata returns `Error::Invalid`. Framework failures expose their cause through `std::error::Error::source()`.

These API updates need no database, stored-file or serialized-job changes. See [application integration](storage-and-delivery.md#application-integration) for what your application is responsible for at runtime.
