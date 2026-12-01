# Associate files with application models

[![Tests](https://img.shields.io/github/actions/workflow/status/spatie/laravel-medialibrary-rust/ci.yml?branch=main&style=flat-square)](https://github.com/spatie/laravel-medialibrary-rust/actions/workflows/ci.yml)
[![License](https://img.shields.io/badge/license-MIT-blue.svg?style=flat-square)](LICENSE.md)

- Associate files with `laravel-rust = 0.1.0` models, store originals on named disks, and generate conversions through native jobs.
- Add [temporary uploads and form components](docs/temporary-uploads.md) with session-bound tokens and server-side validation.
- This package is not published to crates.io.

## Support us

[<img src="https://spatie.be/github-ad-image/laravel-medialibrary.jpg" alt="Support Spatie's open source work" width="419px" />](https://spatie.be/github-ad-click/laravel-medialibrary)

- Support our [open source work](https://spatie.be/open-source) by [buying one of our paid products](https://spatie.be/open-source/support-us).

- Send us a postcard mentioning the packages you use. Our address is on the [contact page](https://spatie.be/about-us); received postcards appear on our [postcard wall](https://spatie.be/open-source/postcards).

## Installation

- Install Rust 1.99 or newer and add a local path dependency:

```toml
[dependencies]
spatie-laravel-medialibrary = { path = "../laravel-medialibrary-rust" }
```

- Register `service_provider()`, configure the database and disks, then run migrations. See [installation and setup](docs/installation-setup.md).

## Usage

```rust
# fn main() -> laravel::Result<()> {
# tokio::runtime::Runtime::new()?.block_on(async {
# use laravel::testing::InteractsWithDatabase;
# let directory = tempfile::tempdir()?;
# let app = laravel::Application::configure().for_testing("./")
#     .with_envs([("DATABASE_URL", "sqlite::memory:")])
#     .with_providers(|providers| { providers.add(spatie_medialibrary::service_provider()); })
#     .refresh_database().create();
# app.scope(async || {
# let _files = laravel::storage::fake("public")?;
# let path_to_file = directory.path().join("photo.jpg");
# std::fs::write(&path_to_file, include_bytes!(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/fit.jpg")))?;
use spatie_medialibrary::{Collection, Conversion, Fit, MediaLibrary, ModelRef};

let mut library = MediaLibrary::new();
library.register_collection("Article", Collection::new("photos")
    .accepts_mime_types(["image/jpeg", "image/png"])
    .conversion(Conversion::new("thumb").fit(Fit::Crop, 160, 100)
        .non_queued().non_optimized()));
let owner = ModelRef::new("Article", 42);
let media = library.add_media(&owner, &path_to_file)?
    .preserving_original()
    .to_media_collection("photos", None).await?;
let thumbnail = library.get_url(&media, "thumb").await?;
# assert!(media.has_generated_conversion("thumb"));
# assert!(!thumbnail.is_empty());
# assert_eq!(image::load_from_memory(&library.download(&media, "thumb").await?.bytes)?.width(), 160);
# Ok(())
# }).await
# })
# }
```

- Derive owner references from persisted models with `HasMedia::media_owner()`. Register model-specific definitions with `register_model(&model)?`. See [preparing your model](docs/basic-usage/preparing-your-model.md).
- Configure mutable libraries with chainable registration methods. Collection, conversion and file-adder setters consume their values; use the returned definition.
- Select a native media model with `use_media_model::<M>()`, including its own table, columns and creating hooks.
- Select native conversion and responsive job types with `conversion_job(...)` and `responsive_job(...)`. Register the configured library in the application container so workers use the same model and strategies.
- Run `queue:work --queue=media` for queued conversions and file cleanup. See [maintenance](docs/advanced-usage/maintenance.md).
- Use the in-process image engine for basic still-image operations, or install native programs for advanced effects, animation and PDF/SVG/video generation. See [requirements](docs/requirements.md) and [conversions](docs/converting-images/defining-conversions.md).
- Read [storage and delivery guarantees](docs/storage-and-delivery.md) before deploying. Native soft deletes and deferred scheduling are unavailable in the pinned framework; queue dispatch is not an atomic outbox.

## Testing

- Run `./.agents/setup`, then `./scripts/check` for rustfmt, strict Clippy, tests, executable Markdown and warning-free API docs.
- Install the [native programs](docs/requirements.md), then run `cargo test --locked --test image_operations --test native_generators -- --ignored`.
- Install `cargo-audit` with `cargo install cargo-audit --locked`, then run `cargo audit --file Cargo.lock`.
- Integration tests boot native applications, migrate SQLite, write storage files, execute workers and reopen records. See [all quality checks](docs/testing.md).

## Changelog

- See [CHANGELOG.md](CHANGELOG.md).

## Contributing

- See [CONTRIBUTING.md](CONTRIBUTING.md) and the [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/).
- For AI-assisted contributions, use Apollo's [rust-best-practices skill](https://github.com/apollographql/skills/tree/main/skills/rust-best-practices).

## Security Vulnerabilities

- Report vulnerabilities privately using the instructions in [SECURITY.md](SECURITY.md).

## Credits

- [Freek Van der Herten](https://github.com/freekmurze)
- [All contributors](https://github.com/spatie/laravel-medialibrary-rust/graphs/contributors)

## License

- The MIT License (MIT). See [LICENSE.md](LICENSE.md).
