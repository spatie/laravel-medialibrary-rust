mod support;

use laravel::{
    Application, db, event, queue, storage,
    testing::{InteractsWithDatabase, MakesConsoleRequests},
};
use serde_json::json;
use spatie_medialibrary::*;

fn application() -> Application {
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
        .create()
}

#[test]
fn framework_failures_expose_their_source() {
    let error = Error::from(laravel::Error::msg("disk unavailable"));
    assert_eq!(
        std::error::Error::source(&error).unwrap().to_string(),
        "disk unavailable"
    );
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
    fn original_file_name(&self, _name: &str) -> String {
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
        .add_media_from_bytes(&owner, "source.png", support::image())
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
