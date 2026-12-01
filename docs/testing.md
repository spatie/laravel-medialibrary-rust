---
title: Testing
weight: 99
---

- Run `./scripts/check` for formatting, strict Clippy, all-target/all-feature tests, executable guides, doctests and warning-free API docs. Rust 1.99+ is required.
- Integration tests boot applications with `service_provider()`, migrate SQLite, write local files, and execute native database workers and maintenance commands.
- Regression tests use the framework's testing tools:

- `#[laravel::test]` boots application-scoped tests; `for_testing(...).refresh_database()` runs real SQLite migrations.
- `storage::fake(name)` checks file contents and existence on separate originals/derivatives disks.
- `queue::fake()` checks native job types, queues and connections; separate worker tests execute the serialized jobs for real.
- `event::fake()` checks typed conversion and collection event payloads, including rollback suppression.
- `laravel::http::client::fake()` intercepts default URL ingestion. Download regressions cover multi-chunk size boundaries, misleading response lengths, HTTP failures, URL restrictions and synchronous custom stream overrides.
- Native database assertions check persisted rows and jobs. Custom model/job regressions use a real custom table, native creating hooks, a database worker and maintenance commands.
- HTTP regressions check the provider's embedded browser assets, MIME types, hash-versioned URLs and application files in `public/vendor/media-library/`. Public upload handlers also support application-owned paths and handler-based URL generation.

- Refreshed in-memory fixtures use `for_testing("./")` to avoid framework 0.1.0's Windows absolute-path URL round-trip bug. File-backed tests use absolute temporary paths and real workers.
- Coverage includes owners and deletion hooks, restart persistence, conversion output, cleanup, rollback, typed errors, events, revision conflicts, rename rollback, collections, ordering, ZIP contents, responsive variants and scoped cleanup.
- Raster tests check fit geometry, transparent canvases, operation order, JPEG transparency and quality boundaries. Native tests check animation frames, timing and loop counts.
- The README workflow creates media and checks the generated thumbnail. Guide examples run inside isolated native applications; they are not compile-only checks.
- Install ImageMagick 7, Poppler and FFmpeg to run native conversion tests:

```sh
cargo test --locked --all-features --test image_operations --test native_generators -- --ignored
```

- CI runs stable on Linux/macOS/Windows, minimum Rust 1.99 on Linux, native conversions on macOS, and a RustSec audit. It does not publish crates or documentation.
- CI also compiles PostgreSQL-only and MySQL-only consuming applications and checks their feature graphs exclude SQLite. Qualify live cloud storage and non-SQLite database execution separately.
- Laravel 0.1.0 requires at least one concrete database driver to compile its database module. For package verification, use `cargo package --locked --features laravel/database-sqlite`. For API docs, use `cargo doc --locked --all-features --features laravel/database-sqlite --no-deps`; docs.rs selects this feature too. These build settings do not enable SQLite for consuming applications.
