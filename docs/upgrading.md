---
title: Upgrading
weight: 5
---

- Back up records and files before upgrading. Schema and serialized-job changes need an explicit migration; verify representative rows and files before importing production data.
- Copy the Image Optimizer [workspace-root patch](installation-setup.md) into the application, then regenerate `Cargo.lock`. Keep one revision of `spatie-image` and `spatie-image-optimizer` across direct and transitive dependencies.
- Library configuration and registration methods return `&mut Self`. `use_media_model` and `register_model` return `Result<&mut Self>`. Existing calls ending in `;` or `?;` still work. Update wrappers or function-pointer types that require `()`; wrappers can call the method and then return `Ok(())`.
- Use returned `Collection`, `Conversion`, `GeneratingProcessor` and `FileAdder` values. Ignoring a consuming builder now warns; adding a file still requires awaiting `to_media_collection`.
- Match domain error variants directly across native transaction boundaries. Missing-media deletion returns `Error::NotFound`; invalid metadata saves return `Error::Invalid`. Framework failures expose their cause through `std::error::Error::source()`.
- No database, stored-file or serialized-job changes are needed for these API updates. See [application integration](storage-and-delivery.md#application-integration) for runtime responsibilities.
