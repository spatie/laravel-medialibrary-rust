# Associate files with Rust application models

Store files on named disks, organize them into collections, and generate image conversions through application jobs.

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
# Ok(())
# }).await
# })
# }
```

## Support us

[<img src="https://spatie.be/github-ad-image/laravel-medialibrary-rust.jpg" width="419px" />](https://spatie.be/github-ad-click/laravel-medialibrary-rust)

We invest a lot of resources into creating [best in class open source packages](https://spatie.be/open-source). You can support us by [buying one of our paid products](https://spatie.be/open-source/support-us).

We highly appreciate you sending us a postcard from your hometown, mentioning which of our package(s) you are using. You'll find our address on [our contact page](https://spatie.be/about-us). We publish all received postcards on [our virtual postcard wall](https://spatie.be/open-source/postcards).

## Documentation

All documentation is available [on our documentation site](https://spatie.be/docs/laravel-medialibrary-rust/v1/introduction).

You can install the package with Cargo:

```sh
cargo add spatie-laravel-medialibrary
```

## Testing

```sh
cargo test --locked --all-targets --all-features
cargo test --locked --doc --all-features
```

## Changelog

Please see [CHANGELOG](CHANGELOG.md) for more information on what has changed recently.

## Contributing

Please see [CONTRIBUTING](CONTRIBUTING.md) for details.

## Security vulnerabilities

Please review [our security policy](SECURITY.md) on how to report security vulnerabilities.

## Credits

- [Freek Van der Herten](https://github.com/freekmurze)
- [All Contributors](https://github.com/spatie/laravel-medialibrary-rust/graphs/contributors)

## License

The MIT License (MIT). Please see [License File](LICENSE.md) for more information.
