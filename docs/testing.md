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
- Native database assertions check persisted rows and jobs. Custom model/job regressions use a real custom table, native creating hooks, a database worker and maintenance commands.

- Refreshed in-memory fixtures use `for_testing("./")` to avoid framework 0.1.0's Windows absolute-path URL round-trip bug. File-backed tests use absolute temporary paths and real workers.
- Coverage includes owners and deletion hooks, restart persistence, conversion output, cleanup, rollback, typed errors, events, revision conflicts, rename rollback, collections, ordering, ZIP contents, responsive variants and scoped cleanup.
- Raster tests check fit geometry, transparent canvases, operation order, JPEG transparency and quality boundaries. Native tests check animation frames, timing and loop counts.
- The README workflow creates media and checks the generated thumbnail. Guide examples run inside isolated native applications; they are not compile-only checks.
- Install ImageMagick 7, Poppler and FFmpeg to run native conversion tests:

```sh
cargo test --locked --all-features --test image_operations --test native_generators -- --ignored
```

- CI runs stable on Linux/macOS/Windows, minimum Rust 1.99 on Linux, native conversions on macOS, and a RustSec audit. It does not publish crates or documentation.
- Qualify live cloud storage and non-SQLite databases separately.
