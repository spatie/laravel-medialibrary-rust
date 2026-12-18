---
title: Testing
weight: 99
---

This page explains how the package itself is tested, and which commands you can run when you contribute.

## Running the checks

Run `./scripts/check` to run everything at once. It checks formatting, runs strict Clippy, runs the tests for all targets and features, the executable guides and the doctests, and builds the API docs without warnings. You need Rust 1.99+.

## What the tests cover

The integration tests boot applications with `service_provider()`, migrate SQLite, write local files, and execute native database workers and maintenance commands.

The regression tests use the framework's testing tools:

- `#[laravel::test]` boots application-scoped tests, and `for_testing(...).refresh_database()` runs real SQLite migrations.
- `storage::fake(name)` checks file contents and existence on separate disks for originals and derivatives.
- `queue::fake()` checks native job types, queues and connections. Separate worker tests execute the serialized jobs for real.
- `event::fake()` checks typed conversion and collection event payloads, including suppression on rollback.
- `laravel::http::client::fake()` intercepts the default URL ingestion. The download regressions cover size boundaries across multiple chunks, misleading response lengths, HTTP failures, URL restrictions and synchronous custom stream overrides.
- Native database assertions check persisted rows and jobs. The custom model and job regressions use a real custom table, native creating hooks, a database worker and maintenance commands.
- HTTP regressions check the provider's embedded browser assets, their MIME types, the hash-versioned URLs and application files in `public/vendor/media-library/`. They also check that the public upload handlers work on application-owned paths with handler-based URL generation.

Refreshed in-memory fixtures use `for_testing("./")`. This avoids a bug in framework 0.1.0 where absolute Windows paths don't survive a URL round trip. File-backed tests use absolute temporary paths and real workers.

The tests cover owners and deletion hooks, persistence across restarts, conversion output, cleanup, rollback, typed errors, events, revision conflicts, writes made during a conversion, rename rollback, collections, ordering, ZIP contents, responsive variants and scoped cleanup.

The raster tests check fit geometry, transparent canvases, operation order, JPEG transparency and quality boundaries. The native tests check animation frames, timing and loop counts.

The README workflow creates media and checks the generated thumbnail. The guide examples run inside isolated native applications, so they are real tests, not compile-only checks.

## Native conversion tests

To run the native conversion tests, install ImageMagick 7, Poppler and FFmpeg. Then run:

```sh
cargo test --locked --all-features --test image_operations --test native_generators -- --ignored
```

## Continuous integration

CI runs the stable toolchain on Linux, macOS and Windows, the minimum Rust version 1.99 on Linux, the native conversions on macOS, and a RustSec audit. It does not publish crates or documentation.

CI also compiles consuming applications that only use PostgreSQL or only use MySQL, and checks that their feature graphs exclude SQLite. Live cloud storage and execution against databases other than SQLite need to be qualified separately.

## Packaging and API docs

Laravel 0.1.0 needs at least one concrete database driver to compile its database module. To verify the package, use `cargo package --locked --features laravel/database-sqlite`. To build the API docs, use `cargo doc --locked --all-features --features laravel/database-sqlite --no-deps`. docs.rs selects this feature too. These build settings don't enable SQLite for consuming applications.
