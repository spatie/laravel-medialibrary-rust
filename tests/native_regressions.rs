mod support;

use laravel::{
    Application, db, event,
    event::Event,
    foundation::ApplicationBuilder,
    queue, storage,
    testing::{InteractsWithDatabase, MakesConsoleRequests, MakesHttpRequests},
};
use serde_json::json;
use spatie_medialibrary::*;

#[laravel::test]
async fn provider_serves_embedded_assets_with_application_overrides() -> laravel::Result<()> {
    let root = tempfile::tempdir()?;
    let overrides = root.path().join("public/vendor/media-library");
    std::fs::create_dir_all(&overrides)?;
    std::fs::write(overrides.join("uploads.css"), "/* application styles */")?;
    let app = Application::configure()
        .for_testing(root.path())
        .with_providers(|providers| {
            providers.add(service_provider());
        })
        .create();

    for (file, expected, content_type) in [
        (
            "responsive.js",
            include_str!("../resources/responsive.js"),
            "text/javascript",
        ),
        (
            "responsive.css",
            include_str!("../resources/responsive.css"),
            "text/css",
        ),
        ("uploads.js", uploads::COMPONENT_SCRIPT, "text/javascript"),
        ("uploads.css", "/* application styles */", "text/css"),
    ] {
        let url = app
            .scope(async || laravel::url::vendor_asset("media-library", file))
            .await;
        assert!(url.contains(&format!("/vendor/media-library/{file}?id=")));
        app.get(url)
            .await
            .assert_ok()
            .assert_header("content-type", content_type)
            .assert_see_html(expected);
    }
    app.get("/vendor/media-library/missing.js")
        .await
        .assert_not_found();
    Ok(())
}

fn application() -> Application {
    configure().create()
}

fn configure() -> ApplicationBuilder {
    Application::configure()
        // Refresh round-trips SQLx's relative memory filename as a URL. A Windows drive prefix
        // becomes an invalid URL port; a relative root ending in a forward slash avoids that.
        .for_testing("./")
        .with_envs([
            ("DATABASE_URL", "sqlite::memory:"),
            ("MEDIA_DISK", "public"),
            ("MEDIA_CONVERSIONS_DISK", "conversions"),
            ("MEDIA_QUEUE", "derivatives"),
            ("MEDIA_QUEUE_CONNECTION", "database"),
            ("QUEUE_CONVERSIONS_BY_DEFAULT", "false"),
            ("MEDIA_MAX_FILE_SIZE", "1048576"),
        ])
        .with_providers(|providers| {
            providers.add(service_provider());
        })
        .with_migrations(support::migrations())
        .with_config(|config, _| {
            use laravel::config::filesystems::LocalDisk;
            config.filesystems.add_disk(
                "public",
                LocalDisk::new("storage/media").public().mount("/media"),
            );
            config.filesystems.add_disk(
                "conversions",
                LocalDisk::new("storage/conversions")
                    .public()
                    .mount("/conversions"),
            );
        })
        .refresh_database()
}

#[test]
fn framework_failures_expose_their_source() {
    let error = Error::from(laravel::Error::msg("disk unavailable"));
    assert_eq!(
        std::error::Error::source(&error).unwrap().to_string(),
        "disk unavailable"
    );
}

// Regression reported by MElkmeshi in #20.
#[laravel::test]
async fn package_migrations_are_optional_without_disabling_the_library() -> laravel::Result<()> {
    for skip in [false, true] {
        let app = Application::configure()
            .for_testing("./")
            .with_env("DB_CONNECTION", "sqlite")
            .with_env("DATABASE_URL", "sqlite::memory:")
            .with_providers(|providers| {
                let provider = service_provider();
                providers.add(if skip {
                    provider.without_migrations()
                } else {
                    provider
                });
            })
            .with_migrations(support::migrations())
            .create();
        app.command("migrate --force --no-interaction")
            .await
            .assert_successful();
        app.scope(async || {
            let connection = db::connection("sqlite")?;
            assert_eq!(connection.schema().has_table("media").await?, !skip);
            assert_eq!(
                connection.schema().has_table("temporary_uploads").await?,
                !skip
            );
            assert!(connection.schema().has_table("articles").await?);
            let _library = app.resolve::<MediaLibrary>().await;
            Ok::<_, laravel::Error>(())
        })
        .await?;
        app.get("/vendor/media-library/uploads.js")
            .await
            .assert_ok();
    }
    Ok(())
}

#[laravel::test(app = crate::application)]
async fn deleting_missing_media_returns_its_not_found_error(
    _app: Application,
) -> laravel::Result<()> {
    let error = MediaLibrary::new().delete_media(91).await.unwrap_err();
    assert!(matches!(error, Error::NotFound(91)), "{error:?}");
    Ok(())
}

#[laravel::test(app = crate::application)]
async fn saving_a_changed_owner_returns_invalid_input_without_modifying_media(
    _app: Application,
) -> laravel::Result<()> {
    let _files = storage::fake("public")?;
    let library = MediaLibrary::new();
    let owner = ModelRef::new("article", 7);
    let mut media = library
        .add_media_from_string(&owner, "original")
        .to_media_collection("documents", None)
        .await?;
    media.owner = ModelRef::new("article", 8);

    let error = library.save(&mut media).await.unwrap_err();

    assert!(matches!(error, Error::Invalid(_)), "{error:?}");
    assert_eq!(library.find(media.id).await?.owner, owner);
    Ok(())
}

// PHP: FileAdder::defaultSanitizer removes `\p{C}` from file names. Spaces and `#` stay,
// because new originals otherwise keep their input file name.
#[laravel::test(app = crate::application)]
async fn invisible_characters_are_removed_from_new_file_names(
    _app: Application,
) -> laravel::Result<()> {
    let files = storage::fake("public")?;
    let library = MediaLibrary::new();
    let owner = ModelRef::new("article", 7);
    for (input, stored) in [
        ("photo\u{202E}gpj.txt", "photogpj.txt"),
        ("in\u{200B}voice\u{FEFF}.txt", "invoice.txt"),
        ("notes\u{7}.txt", "notes.txt"),
        ("private\u{E000}\u{0378}.txt", "private.txt"),
        ("control\0\t\n.txt", "control.txt"),
        ("café-日本語-📷.txt", "café-日本語-📷.txt"),
        ("my notes #1.txt", "my notes #1.txt"),
    ] {
        let media = library
            .add_media_from_string(&owner, "contents")
            .using_file_name(input)
            .to_media_collection("documents", None)
            .await?;
        assert_eq!(media.file_name, stored);
        assert!(
            media.original_path.ends_with(&format!("/{stored}")),
            "{}",
            media.original_path
        );
        assert_eq!(library.find(media.id).await?.file_name, stored);
        files
            .assert_contents(&media.original_path, "contents")
            .await;
    }
    for input in ["\u{202E}\0", ".\u{200B}.", "..\u{200B}/bad.txt"] {
        let error = library
            .add_media_from_string(&owner, "contents")
            .using_file_name(input)
            .to_media_collection("documents", None)
            .await
            .unwrap_err();
        assert!(matches!(error, Error::Invalid(_)), "{input:?}: {error}");
    }
    for input in ["shell.p\u{200B}hp", "shell.p\u{202E}hp.txt"] {
        let error = library
            .add_media_from_string(&owner, "contents")
            .using_file_name(input)
            .to_media_collection("documents", None)
            .await
            .unwrap_err();
        assert!(matches!(error, Error::Rejected(_)), "{input:?}: {error}");
    }
    Ok(())
}

// PHP: InteractsWithMedia fallback accessors; conversion-specific fallback, then default,
// and original while the requested conversion hasn't been generated.
#[laravel::test(app = crate::application)]
async fn fallback_accessors_match_php_before_and_after_conversion(
    _app: Application,
) -> laravel::Result<()> {
    let _originals = storage::fake("public")?;
    let _derivatives = storage::fake("conversions")?;
    let queued = queue::fake();
    let mut library = MediaLibrary::from_config(&laravel::config());
    let owner = ModelRef::new("article", 7);
    library.register_collection(
        "article",
        Collection::new("photos")
            .use_fallback_url("", "/default.png")
            .use_fallback_url("thumb", "/thumb.png")
            .use_fallback_path("", "default.png")
            .use_fallback_path("thumb", "thumb.png"),
    );
    for (name, url, path) in [
        ("thumb", "/thumb.png", "thumb.png"),
        ("other", "/default.png", "default.png"),
    ] {
        assert_eq!(
            library.get_first_media_url(&owner, "photos", name).await?,
            url
        );
        assert_eq!(
            library.get_first_media_path(&owner, "photos", name).await?,
            path
        );
    }
    assert_eq!(
        library
            .get_first_media_url(&owner, "empty", "thumb")
            .await?,
        ""
    );
    library.register_conversion(
        "article",
        Conversion::new("thumb").width(23).queued().non_optimized(),
    );
    let media = library
        .add_media_from_bytes(&owner, "photo.png", support::image())
        .to_media_collection("photos", None)
        .await?;
    assert_eq!(
        library
            .get_first_media_url(&owner, "photos", "thumb")
            .await?,
        library.get_url(&media, "").await?
    );
    assert_eq!(
        library
            .get_first_media_path(&owner, "photos", "thumb")
            .await?,
        media.original_path
    );
    queued.assert_pushed_times::<MediaJob>(1);
    library
        .perform_conversion(
            media.id,
            &Conversion::new("thumb").width(23).non_optimized(),
        )
        .await?;
    let media = library.find(media.id).await?;
    assert_eq!(
        library
            .get_first_media_url(&owner, "photos", "thumb")
            .await?,
        library.get_url(&media, "thumb").await?
    );
    assert_eq!(
        library
            .get_first_media_path(&owner, "photos", "thumb")
            .await?,
        media.generated_conversions["thumb"]
    );
    Ok(())
}

// PHP: Conversions/Commands/RegenerateCommandTest's missing-file and separate-disk cases.
#[laravel::test(app = crate::application)]
async fn regenerate_only_missing_reads_the_disk_and_preserves_existing_files(
    app: Application,
) -> laravel::Result<()> {
    let originals = storage::fake("public")?;
    let derivatives = storage::fake("conversions")?;
    let mut library = MediaLibrary::from_config(&laravel::config());
    library.register_conversion(
        "article",
        Conversion::new("thumb")
            .width(19)
            .with_responsive_images()
            .non_optimized(),
    );
    app.swap(library.clone());
    let owner = ModelRef::new("article", 3);
    let existing = library
        .add_media_from_bytes(&owner, "keep.png", support::image())
        .to_media_collection("photos", None)
        .await?;
    let missing = library
        .add_media_from_bytes(&owner, "missing.png", support::image())
        .to_media_collection("photos", None)
        .await?;
    derivatives
        .delete(&missing.generated_conversions["thumb"])
        .await?;
    derivatives
        .delete(&existing.responsive_images["thumb"][0].path)
        .await?;
    app.command("media-library:regenerate --only-missing --only=thumb --with-responsive-images")
        .await
        .assert_successful();
    let repaired = library.find(missing.id).await?;
    derivatives
        .assert_exists(&repaired.generated_conversions["thumb"])
        .await;
    assert_ne!(
        repaired.generated_conversions["thumb"],
        missing.generated_conversions["thumb"]
    );
    assert_eq!(
        library.find(existing.id).await?.generated_conversions,
        existing.generated_conversions
    );
    let repaired_variants = library.find(existing.id).await?;
    assert!(
        library
            .responsive_images_exist(&repaired_variants, "thumb")
            .await?
    );
    assert_ne!(
        repaired_variants.responsive_images["thumb"],
        existing.responsive_images["thumb"]
    );
    assert!(library.responsive_images_exist(&repaired, "").await?);
    originals
        .assert_contents(&missing.original_path, support::image())
        .await;
    app.assert_database_has(
        "media",
        json!({"id": missing.id, "collection_name": "photos"}),
    )
    .await;
    let queued = queue::fake();
    derivatives
        .delete(&repaired.generated_conversions["thumb"])
        .await?;
    app.command("media-library:regenerate --only-missing --queue-all")
        .await
        .assert_successful();
    queued
        .assert_pushed_times::<MediaJob>(1)
        .assert_pushed_where::<MediaJob>(|job| {
            job.media_id == missing.id
                && job.queue() == "derivatives"
                && job.connection() == "database"
        });
    Ok(())
}

#[laravel::test(app = crate::application)]
async fn replacement_and_deprecated_cleanup_wait_for_commit(
    app: Application,
) -> laravel::Result<()> {
    let originals = storage::fake("public")?;
    let derivatives = storage::fake("conversions")?;
    let mut library = MediaLibrary::from_config(&laravel::config());
    let conversion = Conversion::new("old")
        .width(31)
        .with_responsive_images()
        .non_optimized();
    library.register_conversion("article", conversion.clone());
    let media = library
        .add_media_from_bytes(&ModelRef::new("article", 5), "source.png", support::image())
        .to_media_collection("photos", None)
        .await?;
    let previous = media.generated_conversions["old"].clone();
    let previous_responsive = media.responsive_images["old"].clone();
    let cancelled: laravel::Result<()> = db::transaction(async |_| {
        library.perform_conversion(media.id, &conversion).await?;
        derivatives.assert_exists(&previous).await;
        Err(Error::Invalid("cancel replacement".into()).into())
    })
    .await;
    assert!(cancelled.is_err());
    assert_eq!(library.find(media.id).await?, media);
    derivatives.assert_exists(&previous).await;
    library.perform_conversion(media.id, &conversion).await?;
    derivatives.assert_missing(&previous).await;
    for image in &previous_responsive {
        derivatives.assert_missing(&image.path).await;
    }
    let replaced = library.find(media.id).await?;
    derivatives
        .assert_exists(&replaced.generated_conversions["old"])
        .await;
    library.generate_responsive_images(media.id, "").await?;
    let without_conversion = MediaLibrary::from_config(&laravel::config());
    app.swap(without_conversion.clone());
    app.command("media-library:clean --deprecated-conversions --dry-run")
        .await
        .assert_successful();
    derivatives
        .assert_exists(&replaced.generated_conversions["old"])
        .await;
    let cancelled: laravel::Result<()> = db::transaction(async |_| {
        without_conversion
            .clean_deprecated(&Selection::default(), false)
            .await?;
        Err(Error::Invalid("cancel cleanup".into()).into())
    })
    .await;
    assert!(cancelled.is_err());
    derivatives
        .assert_exists(&replaced.generated_conversions["old"])
        .await;
    app.command("media-library:clean --deprecated-conversions")
        .await
        .assert_successful();
    let cleaned = without_conversion.find(media.id).await?;
    assert!(cleaned.generated_conversions.is_empty());
    assert!(!cleaned.responsive_images.contains_key("old"));
    assert!(!cleaned.placeholders.contains_key("old"));
    assert!(
        without_conversion
            .responsive_images_exist(&cleaned, "")
            .await?
    );
    derivatives
        .assert_missing(&replaced.generated_conversions["old"])
        .await;
    for image in &replaced.responsive_images["old"] {
        derivatives.assert_missing(&image.path).await;
    }
    library.perform_conversion(media.id, &conversion).await?;
    let responsive = library.find(media.id).await?;
    library
        .perform_conversion(media.id, &Conversion::new("old").width(17).non_optimized())
        .await?;
    let plain = library.find(media.id).await?;
    assert!(!plain.responsive_images.contains_key("old"));
    assert!(!plain.placeholders.contains_key("old"));
    for image in &responsive.responsive_images["old"] {
        derivatives.assert_missing(&image.path).await;
    }
    originals
        .assert_contents(&media.original_path, support::image())
        .await;
    Ok(())
}

// PHP: queue_conversions_by_default must not override a conversion's explicit queued().
#[laravel::test(app = crate::application)]
async fn environment_defaults_and_explicit_queue_choices_work(
    app: Application,
) -> laravel::Result<()> {
    let _originals = storage::fake("public")?;
    let derivatives = storage::fake("conversions")?;
    let queued = queue::fake();
    let mut library = (*app.resolve::<MediaLibrary>().await).clone();
    assert_eq!(library.config.max_file_size, 1_048_576);
    assert!(!library.config.queue_conversions_by_default);
    library.register_conversion(
        "article",
        Conversion::new("default").width(11).non_optimized(),
    );
    library.register_conversion(
        "article",
        Conversion::new("queued").width(17).queued().non_optimized(),
    );
    library.register_conversion(
        "article",
        Conversion::new("inline")
            .width(29)
            .non_queued()
            .non_optimized(),
    );
    let media = library
        .add_media_from_bytes(&ModelRef::new("article", 1), "source.png", support::image())
        .to_media_collection("photos", None)
        .await?;
    for name in ["default", "inline"] {
        derivatives
            .assert_exists(&media.generated_conversions[name])
            .await;
    }
    assert!(!media.has_generated_conversion("queued"));
    queued
        .assert_pushed_times::<MediaJob>(1)
        .assert_pushed_where::<MediaJob>(|job| {
            job.conversion
                .as_ref()
                .is_some_and(|conversion| conversion.name == "queued")
                && job.queue() == "derivatives"
                && job.connection() == "database"
        });
    Ok(())
}

fn configured_application() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("MEDIA_QUEUE", "environment"),
            ("MEDIA_MAX_FILE_SIZE", "4096"),
        ])
        .with_providers(|providers| {
            providers.add(service_provider());
        })
        .with_config(|config, _| {
            let mut media = config.section::<Config>().clone();
            media.queue_name = "application".into();
            config.set(media);
        })
        .create()
}

#[laravel::test(app = crate::configured_application)]
async fn application_config_overrides_environment_without_losing_other_defaults(app: Application) {
    let library = app.resolve::<MediaLibrary>().await;
    assert_eq!(library.config.queue_name, "application");
    assert_eq!(library.config.max_file_size, 4096);
    assert!(library.config.queue_conversions_by_default);
}

#[test]
fn invalid_environment_values_fail_native_startup() {
    let error = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([("MEDIA_MAX_FILE_SIZE", "not-a-size")])
        .with_providers(|providers| {
            providers.add(service_provider());
        })
        .try_create()
        .unwrap_err();
    assert!(matches!(error, laravel::foundation::StartupError::Env(_)));
    assert!(error.to_string().contains("MEDIA_MAX_FILE_SIZE"));
}

struct CustomNames;
impl FileNamer for CustomNames {
    fn original_file_name(&self, name: &str) -> String {
        assert_eq!(name, "source.png");
        "renamed.png".into()
    }
    fn conversion_file_name(&self, _media: &Media, conversion: &str, extension: &str) -> String {
        format!("custom-{conversion}.{extension}")
    }
    fn responsive_file_name(
        &self,
        _media: &Media,
        _conversion: &str,
        width: u32,
        height: u32,
    ) -> String {
        format!("custom-responsive-{width}-{height}.jpg")
    }
}

// PHP: original/conversion/responsive file namers and conversion event payload tests.
#[laravel::test(app = crate::application)]
async fn naming_hooks_and_typed_events_include_conversion_details(
    _app: Application,
) -> laravel::Result<()> {
    let originals = storage::fake("public")?;
    let derivatives = storage::fake("conversions")?;
    let events = event::fake();
    let _queued = queue::fake();
    let mut library = MediaLibrary::from_config(&laravel::config());
    library.file_namer(CustomNames);
    library.register_conversion(
        "article",
        Conversion::new("thumb")
            .width(27)
            .with_responsive_images()
            .non_optimized(),
    );
    let owner = ModelRef::new("article", 9);
    let media = library
        .add_media_from_bytes(&owner, "source\u{202E}.png", support::image())
        .to_media_collection("photos", None)
        .await?;
    assert_eq!(media.file_name, "renamed.png");
    originals
        .assert_contents(&media.original_path, support::image())
        .await;
    assert!(media.generated_conversions["thumb"].ends_with("/custom-thumb.jpg"));
    for image in &media.responsive_images["thumb"] {
        assert!(image.path.contains("/custom-responsive-"));
        derivatives.assert_exists(&image.path).await;
    }
    let started = events.dispatched::<ConversionWillStart>();
    assert_eq!(started.len(), 1);
    assert_eq!(started[0].conversion.name, "thumb");
    let completed = events.dispatched::<ConversionCompleted>();
    assert_eq!(completed.len(), 1);
    assert_eq!(completed[0].path, media.generated_conversions["thumb"]);
    assert_eq!(completed[0].media.id, media.id);
    let cancelled: laravel::Result<()> = db::transaction(async |_| {
        library.clear_media_collection(&owner, "photos").await?;
        Err(Error::Invalid("cancel clear".into()).into())
    })
    .await;
    assert!(cancelled.is_err());
    assert!(events.dispatched::<CollectionCleared>().is_empty());
    library.clear_media_collection(&owner, "photos").await?;
    assert_eq!(events.dispatched::<CollectionCleared>()[0].owner, owner);
    Ok(())
}

#[laravel::test(app = crate::application)]
async fn url_ingestion_uses_native_http_fakes_and_counts_all_stream_chunks(
    _app: Application,
) -> laravel::Result<()> {
    use laravel::http::client;

    let originals = storage::fake("public")?;
    let http = client::fake()
        .with("https://files.example/boundary.txt", "abc\ndef")
        .with(
            "https://files.example/oversize.txt",
            client::response()
                .header("content-length", "1")
                .body("abc\ndefg"),
        )
        .prevent_stray_requests();
    let mut library = MediaLibrary::new();
    library.config.max_file_size = 7;
    let owner = ModelRef::new("article", 31);
    let media = library
        .add_media_from_url(&owner, "https://files.example/boundary.txt")
        .await?
        .to_media_collection("documents", None)
        .await?;

    assert_eq!(media.file_name, "boundary.txt");
    assert_eq!(media.size, 7);
    originals
        .assert_contents(&media.original_path, "abc\ndef")
        .await;
    let error = library
        .add_media_from_url(&owner, "https://files.example/oversize.txt")
        .await
        .err()
        .expect("oversize stream must fail");
    assert!(
        matches!(
            error,
            Error::TooBig {
                actual: 8,
                maximum: 7
            }
        ),
        "{error:?}"
    );
    assert_eq!(library.get_media(&owner, "documents").await?.len(), 1);
    http.assert_sent_count(2);
    Ok(())
}

#[laravel::test(app = crate::application)]
async fn url_ingestion_rejects_credentials_schemes_and_http_failures(
    _app: Application,
) -> laravel::Result<()> {
    use laravel::http::client;

    let http = client::fake()
        .with("https://files.example/missing.txt", 404)
        .with(
            "https://files.example/unavailable.txt",
            client::failed_connection(),
        )
        .prevent_stray_requests();
    let library = MediaLibrary::new();
    let owner = ModelRef::new("article", 32);
    for url in [
        "file:///etc/passwd",
        "ftp://files.example/file.txt",
        "https://user:password@files.example/file.txt",
        "not a URL",
        "https://files.example/missing.txt",
        "https://files.example/unavailable.txt",
    ] {
        let error = library
            .add_media_from_url(&owner, url)
            .await
            .err()
            .expect("download must fail");
        assert!(matches!(error, Error::Download(_)), "{error:?}");
    }
    http.assert_sent_count(2);
    assert_eq!(MediaRecord::query().count().await?, 0);
    Ok(())
}

#[laravel::test(app = crate::application)]
async fn synchronous_custom_downloaders_keep_their_stream_override_and_size_cap(
    _app: Application,
) -> laravel::Result<()> {
    struct StreamDownloader;
    impl Downloader for StreamDownloader {
        fn download(&self, _: &str, _: u64) -> Result<(String, Vec<u8>)> {
            panic!("stream override must take precedence")
        }
        fn stream(&self, _: &str, _: u64) -> Result<(String, Box<dyn std::io::Read + Send>)> {
            Ok((
                "custom.txt".into(),
                Box::new(std::io::Cursor::new("custom")),
            ))
        }
    }
    let originals = storage::fake("public")?;
    let mut library = MediaLibrary::new();
    library.downloader(StreamDownloader);
    library.config.max_file_size = 6;
    let owner = ModelRef::new("article", 33);
    let media = library
        .add_media_from_url(&owner, "custom://source")
        .await?
        .to_media_collection("documents", None)
        .await?;
    originals
        .assert_contents(&media.original_path, "custom")
        .await;

    library.config.max_file_size = 5;
    let error = library
        .add_media_from_url(&owner, "custom://source")
        .await
        .err()
        .expect("oversize custom stream must fail");
    assert!(
        matches!(
            error,
            Error::TooBig {
                actual: 6,
                maximum: 5
            }
        ),
        "{error:?}"
    );
    Ok(())
}

#[laravel::test(app = crate::application)]
async fn async_custom_downloaders_are_rewound_and_cannot_bypass_the_size_limit(
    _app: Application,
) -> laravel::Result<()> {
    struct AsyncDownloader;
    impl Downloader for AsyncDownloader {
        fn download(&self, _: &str, _: u64) -> Result<(String, Vec<u8>)> {
            panic!("async override must take precedence")
        }
        fn fetch(
            self: std::sync::Arc<Self>,
            _: String,
            _: u64,
        ) -> futures_util::future::BoxFuture<'static, Result<(String, tempfile::NamedTempFile)>>
        {
            Box::pin(async {
                use std::io::Write;
                let mut file = tempfile::NamedTempFile::new()?;
                file.write_all(b"async")?;
                Ok(("async.txt".into(), file))
            })
        }
    }
    let originals = storage::fake("public")?;
    let mut library = MediaLibrary::new();
    library.downloader(AsyncDownloader);
    let owner = ModelRef::new("article", 34);
    let media = library
        .add_media_from_url(&owner, "custom://source")
        .await?
        .to_media_collection("documents", None)
        .await?;
    originals
        .assert_contents(&media.original_path, "async")
        .await;

    library.config.max_file_size = 4;
    let error = library
        .add_media_from_url(&owner, "custom://source")
        .await
        .err()
        .expect("oversize custom download must fail");
    assert!(
        matches!(
            error,
            Error::TooBig {
                actual: 5,
                maximum: 4
            }
        ),
        "{error:?}"
    );
    Ok(())
}

/// An application in which someone moves a media to position 7 while its `thumb` conversion runs,
/// after the conversion read the row, when the media has the custom property `reorder_during_thumb`.
fn application_with_a_reorder_during_a_conversion() -> Application {
    configure()
        .with_events(|events, _| {
            events.listen_at_dispatch(async |event: Event<ConversionWillStart>| {
                let media = &event.media;
                if event.conversion.name == "thumb"
                    && media.get_custom_property("reorder_during_thumb").is_some()
                {
                    MediaLibrary::new()
                        .set_new_order(&media.owner, &[media.id], 7)
                        .await?;
                }
                Ok::<_, laravel::Error>(())
            });
        })
        .create()
}

#[laravel::test(app = crate::application_with_a_reorder_during_a_conversion)]
async fn a_conversion_applies_its_result_to_media_reordered_meanwhile(
    _app: Application,
) -> laravel::Result<()> {
    let _originals = storage::fake("public")?;
    let _derivatives = storage::fake("conversions")?;
    let thumb = Conversion::new("thumb")
        .width(24)
        .non_queued()
        .non_optimized();
    let mut library = MediaLibrary::new();
    library.register_conversion("article", thumb.clone());
    let owner = ModelRef::new("article", 7);
    let mut media = library
        .add_media_from_bytes(&owner, "photo.png", support::image())
        .to_media_collection("photos", None)
        .await?;
    media.set_custom_property("reorder_during_thumb", json!(true))?;
    library.save(&mut media).await?;

    library.perform_conversion(media.id, &thumb).await?;

    let media = library.find(media.id).await?;
    assert_eq!(media.order_column, 7);
    assert!(media.has_generated_conversion("thumb"));
    Ok(())
}
