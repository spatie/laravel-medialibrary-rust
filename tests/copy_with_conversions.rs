mod support;

use futures_util::TryStreamExt;
use laravel::{db, storage};
use serde_json::json;
use spatie_medialibrary::*;
use std::sync::{Arc, Mutex};

#[derive(Clone, Default)]
struct Processing(Arc<Mutex<Vec<String>>>);

impl ImageProcessor for Processing {
    fn convert(&self, input: &[u8], mime: &str, conversion: &Conversion) -> Result<Vec<u8>> {
        self.0.lock().unwrap().push(conversion.name.clone());
        RasterProcessor.convert(input, mime, conversion)
    }
}

fn library() -> (MediaLibrary, Processing) {
    let processing = Processing::default();
    let mut library = MediaLibrary::new();
    library.image_processor(processing.clone());
    library.config.responsive_images_scheduling = Scheduling::Immediate;
    (library, processing)
}

fn conversion(name: &str) -> Conversion {
    Conversion::new(name).width(24).non_queued().non_optimized()
}

struct RejectFirstDerivative(Mutex<bool>);

impl UploadVisibility for RejectFirstDerivative {
    fn apply<'a>(
        &'a self,
        _disk: &'a str,
        path: &'a str,
    ) -> futures_util::future::BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            let mut reject = self.0.lock().unwrap();
            if path.contains("/conversions/") && *reject {
                *reject = false;
                return Err(Error::Invalid("visibility denied for copied object".into()));
            }
            Ok(())
        })
    }
}

#[tokio::test]
async fn failed_copy_visibility_regenerates_the_group_without_leaving_an_unpublished_file()
-> laravel::Result<()> {
    let root = tempfile::tempdir()?;
    let (mut library, processing) = library();
    library.register_conversion("article", conversion("thumb"));
    let app = support::application_with(root.path(), library.clone(), support::Events::default());
    support::migrate(&app).await;
    app.scope(async || {
        let owner = ModelRef::new("article", 1);
        let source = library
            .add_media_from_bytes(&owner, "photo.png", support::image())
            .to_media_collection("photos", None)
            .await?;
        processing.0.lock().unwrap().clear();
        library.upload_visibility(RejectFirstDerivative(Mutex::new(true)));
        let copy = library
            .copy_with_conversions(source.id, &owner, "photos", None, None)
            .await?;
        assert_eq!(*processing.0.lock().unwrap(), ["thumb"]);
        assert!(library.conversion_exists(&copy, "thumb").await?);
        assert_eq!(
            storage::disk("public")?
                .all_files(&copy.id.to_string())
                .try_collect::<Vec<_>>()
                .await?
                .len(),
            2
        );
        assert!(library.conversion_exists(&source, "thumb").await?);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn copies_generated_groups_without_processing_or_queueing_and_keeps_ordinary_copy_unchanged()
-> laravel::Result<()> {
    let root = tempfile::tempdir()?;
    let (mut library, processing) = library();
    library.register_conversion("article", conversion("thumb").with_responsive_images());
    library.register_collection(
        "article",
        Collection::new("photos").with_responsive_images(),
    );
    let app = support::application_with(root.path(), library.clone(), support::Events::default());
    support::migrate(&app).await;
    app.scope(async || {
        let owner = ModelRef::new("article", 1);
        let source = library
            .add_media_from_bytes(&owner, "photo.png", support::image())
            .using_name("Gallery photo")
            .set_order(9)
            .with_custom_properties(json!({"caption": "Keep me"}))
            .to_media_collection("photos", None)
            .await?;
        let original = library.download(&source, "thumb").await?.bytes;
        processing.0.lock().unwrap().clear();
        let mut queued = library.clone();
        queued.config.responsive_images_scheduling = Scheduling::Queued;
        queued.register_conversion(
            "article",
            Conversion::new("thumb")
                .width(24)
                .with_responsive_images()
                .non_optimized(),
        );
        let copy = queued
            .copy_with_conversions(
                source.id,
                &ModelRef::new("article", 2),
                "photos",
                None,
                None,
            )
            .await?;
        assert!(processing.0.lock().unwrap().is_empty());
        assert_eq!(db::table("jobs").count().await?, 0);
        assert_eq!(library.download(&copy, "thumb").await?.bytes, original);
        assert_eq!(copy.placeholders, source.placeholders);
        assert_eq!(copy.name, source.name);
        assert_eq!(copy.order_column, 9);
        assert_eq!(copy.custom_properties, source.custom_properties);
        assert_ne!(copy.uuid, source.uuid);
        for name in ["", "thumb"] {
            let source_images = &source.responsive_images[name];
            let copy_images = &copy.responsive_images[name];
            assert_eq!(source_images.len(), copy_images.len());
            for (source, copy) in source_images.iter().zip(copy_images) {
                assert_ne!(source.path, copy.path);
                assert_eq!(
                    storage::disk("public")?.get(&source.path).await?,
                    storage::disk("public")?.get(&copy.path).await?
                );
            }
        }
        library.copy_to(source.id, &owner, "photos", None).await?;
        assert!(!processing.0.lock().unwrap().is_empty());
        Ok(())
    })
    .await
}

#[tokio::test]
async fn generates_only_missing_uncopyable_and_different_format_conversions() -> laravel::Result<()>
{
    let root = tempfile::tempdir()?;
    let (mut library, processing) = library();
    for name in ["copied", "lost", "format"] {
        library.register_conversion("source", conversion(name));
    }
    library.register_conversion("source", Conversion::new("pending").non_optimized());
    // A changed width is deliberately not detected when name and format still match.
    library.register_conversion("target", conversion("copied").width(12));
    for name in ["lost", "pending", "new"] {
        library.register_conversion("target", conversion(name));
    }
    library.register_conversion("target", conversion("format").format(OutputFormat::Png));
    library.register_conversion(
        "target",
        conversion("excluded").perform_on_collections(["other"]),
    );
    let app = support::application_with(root.path(), library.clone(), support::Events::default());
    support::migrate(&app).await;
    app.scope(async || {
        let source = library
            .add_media_from_bytes(&ModelRef::new("source", 1), "photo.png", support::image())
            .to_media_collection("photos", None)
            .await?;
        storage::disk("public")?
            .delete(&source.generated_conversions["lost"])
            .await?;
        processing.0.lock().unwrap().clear();
        let copy = library
            .copy_with_conversions(source.id, &ModelRef::new("target", 2), "photos", None, None)
            .await?;
        let mut processed = processing.0.lock().unwrap().clone();
        processed.sort();
        assert_eq!(processed, ["format", "lost", "new", "pending"]);
        assert_eq!(copy.generated_conversions.len(), 5);
        assert_eq!(
            image::load_from_memory(&library.download(&copy, "copied").await?.bytes)?.width(),
            24
        );
        assert_eq!(
            library.download(&copy, "format").await?.content_type,
            "image/png"
        );
        for name in ["lost", "pending", "new"] {
            assert!(library.conversion_exists(&copy, name).await?);
        }
        Ok(())
    })
    .await
}

#[tokio::test]
async fn responsive_groups_regenerate_when_missing_and_are_not_copied_when_disabled()
-> laravel::Result<()> {
    let root = tempfile::tempdir()?;
    let (mut library, processing) = library();
    library.register_conversion("source", conversion("thumb").with_responsive_images());
    library.register_collection("source", Collection::new("photos").with_responsive_images());
    library.register_conversion("target", conversion("thumb").with_responsive_images());
    library.register_conversion("plain", conversion("thumb"));
    let app = support::application_with(root.path(), library.clone(), support::Events::default());
    support::migrate(&app).await;
    app.scope(async || {
        let source = library
            .add_media_from_bytes(&ModelRef::new("source", 1), "photo.png", support::image())
            .to_media_collection("photos", None)
            .await?;
        let plain = library
            .copy_with_conversions(source.id, &ModelRef::new("plain", 2), "photos", None, None)
            .await?;
        assert!(plain.responsive_images.is_empty());
        assert!(plain.placeholders.is_empty());
        let missing = &source.responsive_images["thumb"][0].path;
        storage::disk("public")?.delete(missing).await?;
        processing.0.lock().unwrap().clear();
        let copy = library
            .copy_with_conversions(source.id, &ModelRef::new("target", 3), "photos", None, None)
            .await?;
        assert_eq!(*processing.0.lock().unwrap(), ["thumb", "responsive"]);
        assert!(library.responsive_images_exist(&copy, "thumb").await?);
        assert!(!copy.responsive_images.contains_key(""));
        let files = storage::disk("public")?
            .all_files(&copy.id.to_string())
            .try_collect::<Vec<_>>()
            .await?;
        // The successful conversion copy from the failed group must not be orphaned.
        assert_eq!(
            files.len(),
            1 + copy.generated_conversions.len()
                + copy.responsive_images.values().map(Vec::len).sum::<usize>()
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn renamed_copy_regenerates_original_responsive_names_and_deletes_without_touching_source()
-> laravel::Result<()> {
    let root = tempfile::tempdir()?;
    let (mut library, processing) = library();
    library.register_conversion("article", conversion("thumb").with_responsive_images());
    library.register_collection(
        "article",
        Collection::new("photos").with_responsive_images(),
    );
    let app = support::application_with(root.path(), library.clone(), support::Events::default());
    support::migrate(&app).await;
    app.scope(async || {
        let owner = ModelRef::new("article", 1);
        let source = library
            .add_media_from_bytes(&owner, "photo.png", support::image())
            .to_media_collection("photos", None)
            .await?;
        processing.0.lock().unwrap().clear();
        let copy = library
            .copy_with_conversions(source.id, &owner, "photos", None, Some("renamed.png"))
            .await?;
        assert_eq!(*processing.0.lock().unwrap(), ["responsive"]);
        assert!(copy.generated_conversions["thumb"].ends_with("renamed-thumb.jpg"));
        assert!(
            copy.responsive_images[""]
                .iter()
                .all(|image| image.path.contains("renamed-"))
        );
        library.delete_media(copy.id).await?;
        support::work(&app).await;
        assert!(
            storage::disk("public")?
                .all_files(&copy.id.to_string())
                .try_collect::<Vec<_>>()
                .await?
                .is_empty()
        );
        assert_eq!(library.download(&source, "").await?.bytes, support::image());
        assert!(library.conversion_exists(&source, "thumb").await?);
        assert!(library.responsive_images_exist(&source, "").await?);
        assert!(library.responsive_images_exist(&source, "thumb").await?);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn derivative_disk_controls_reuse_independently_of_the_original_disk() -> laravel::Result<()>
{
    let root = tempfile::tempdir()?;
    let (mut library, processing) = library();
    library.register_conversion("article", conversion("thumb"));
    library.register_collection(
        "article",
        Collection::new("separate").store_conversions_on_disk("conversions"),
    );
    let app = support::application_with(root.path(), library.clone(), support::Events::default());
    support::migrate(&app).await;
    app.scope(async || {
        let owner = ModelRef::new("article", 1);
        let source = library
            .add_media_from_bytes(&owner, "photo.png", support::image())
            .to_media_collection("separate", None)
            .await?;
        processing.0.lock().unwrap().clear();
        let copy = library
            .copy_with_conversions(source.id, &owner, "separate", Some("conversions"), None)
            .await?;
        assert!(processing.0.lock().unwrap().is_empty());
        assert_eq!(copy.disk, "conversions");
        assert_eq!(copy.conversions_disk, "conversions");
        let regenerated = library
            .copy_with_conversions(source.id, &owner, "default", None, None)
            .await?;
        assert_eq!(*processing.0.lock().unwrap(), ["thumb"]);
        assert_eq!(regenerated.conversions_disk, "public");
        assert!(library.conversion_exists(&regenerated, "thumb").await?);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn new_responsive_requirements_generate_instead_of_reusing_a_conversion_alone()
-> laravel::Result<()> {
    let root = tempfile::tempdir()?;
    let (mut library, processing) = library();
    library.register_conversion("source", conversion("thumb"));
    library.register_conversion("target", conversion("thumb").with_responsive_images());
    let app = support::application_with(root.path(), library.clone(), support::Events::default());
    support::migrate(&app).await;
    app.scope(async || {
        let source = library
            .add_media_from_bytes(&ModelRef::new("source", 1), "photo.png", support::image())
            .to_media_collection("photos", None)
            .await?;
        processing.0.lock().unwrap().clear();
        let copy = library
            .copy_with_conversions(source.id, &ModelRef::new("target", 2), "photos", None, None)
            .await?;
        assert_eq!(*processing.0.lock().unwrap(), ["thumb", "responsive"]);
        assert!(library.responsive_images_exist(&copy, "thumb").await?);
        Ok(())
    })
    .await
}

#[tokio::test]
async fn collection_rejections_and_failed_ingestion_leave_the_source_intact() -> laravel::Result<()>
{
    let root = tempfile::tempdir()?;
    let (mut library, _) = library();
    library.register_conversion("article", conversion("thumb"));
    library.register_collection(
        "article",
        Collection::new("reject").accepts_mime_types(["text/plain"]),
    );
    library.register_conversion(
        "article",
        conversion("unsupported")
            .deferred()
            .perform_on_collections(["fail"]),
    );
    let app = support::application_with(root.path(), library.clone(), support::Events::default());
    support::migrate(&app).await;
    app.scope(async || {
        let owner = ModelRef::new("article", 1);
        let source = library
            .add_media_from_bytes(&owner, "photo.png", support::image())
            .to_media_collection("photos", None)
            .await?;
        for collection in ["reject", "fail"] {
            assert!(
                library
                    .copy_with_conversions(source.id, &owner, collection, None, None)
                    .await
                    .is_err()
            );
            assert!(!library.has_media(&owner, collection).await?);
        }
        let files = storage::disk("public")?
            .all_files("")
            .try_collect::<Vec<_>>()
            .await?;
        assert_eq!(files.len(), 2);
        assert_eq!(library.download(&source, "").await?.bytes, support::image());
        assert!(library.conversion_exists(&source, "thumb").await?);
        Ok(())
    })
    .await
}

#[cfg(feature = "s3")]
#[laravel::test]
#[ignore = "requires MEDIA_S3_ENDPOINT pointing to an ACL-enabled S3 test server, executed in Linux CI"]
async fn s3_copy_handles_encoded_rooted_keys_visibility_and_partial_failures() -> laravel::Result<()>
{
    use aws_sdk_s3::{
        Client,
        config::{BehaviorVersion, Credentials, Region},
    };
    use laravel::{
        Application,
        config::{database::ConnectionConfig, filesystems::S3Disk},
    };

    let endpoint = std::env::var("MEDIA_S3_ENDPOINT")?;
    let root = tempfile::tempdir()?;
    let bucket = format!("copy-{}", uuid::Uuid::new_v4());
    let client = Client::from_conf(
        aws_sdk_s3::config::Builder::new()
            .behavior_version(BehaviorVersion::latest())
            .region(Region::new("us-east-1"))
            .credentials_provider(Credentials::new("testing", "testing", None, None, "test"))
            .endpoint_url(&endpoint)
            .force_path_style(true)
            .build(),
    );
    client.create_bucket().bucket(&bucket).send().await?;
    let (mut library, processing) = library();
    library.config.disk = "s3".into();
    library.config.tiny_placeholders = false;
    library.path_generator(DefaultPathGenerator {
        prefix: "copy-root/tenant".into(),
    });
    library.upload_visibility(S3PublicVisibility::new().disk("s3", client.clone(), &bucket));
    library.register_conversion("article", conversion("thumb").with_responsive_images());
    library.register_conversion("article", conversion("stable"));
    let database = root.path().join("database.sqlite");
    let disk = S3Disk::new(&bucket, "us-east-1")
        .endpoint(&endpoint)
        .path_style()
        .credentials("testing", "testing");
    let app = Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(service_provider());
        })
        .with_config(move |config, _| {
            config.database.default = "sqlite".into();
            config.database.add_connection(
                "sqlite",
                ConnectionConfig::new(format!("sqlite://{}?mode=rwc", database.display())),
            );
            config.filesystems.add_disk("s3", disk);
        })
        .with_services({
            let library = library.clone();
            move |services| {
                services.instance(library);
            }
        })
        .create();
    support::migrate(&app).await;
    let result = app
        .scope(async || {
            let owner = ModelRef::new("article", 1);
            let source = library
                .add_media_from_bytes(&owner, "source #25%.png", support::image())
                .to_media_collection("photos", None)
                .await?;
            processing.0.lock().unwrap().clear();
            let copy = library
                .copy_with_conversions(source.id, &owner, "photos", None, Some("copy #25%.png"))
                .await?;
            assert!(processing.0.lock().unwrap().is_empty());
            assert!(copy.generated_conversions["thumb"].starts_with("copy-root/tenant/"));
            assert!(copy.generated_conversions["thumb"].ends_with("copy #25%-thumb.jpg"));
            let http = reqwest::Client::new();
            for path in copy.generated_conversions.values().chain(
                copy.responsive_images
                    .values()
                    .flatten()
                    .map(|image| &image.path),
            ) {
                let response = http
                    .get(storage::disk("s3")?.url(path).await?)
                    .send()
                    .await?;
                assert_eq!(response.status(), 200);
                assert!(!response.bytes().await?.is_empty());
            }
            assert_eq!(
                library.download(&source, "thumb").await?.bytes,
                library.download(&copy, "thumb").await?.bytes
            );
            storage::disk("s3")?
                .delete(&source.responsive_images["thumb"][0].path)
                .await?;
            let fallback = library
                .copy_with_conversions(source.id, &owner, "photos", None, None)
                .await?;
            assert_eq!(*processing.0.lock().unwrap(), ["thumb", "responsive"]);
            assert!(library.responsive_images_exist(&fallback, "thumb").await?);
            let files = storage::disk("s3")?
                .all_files(&format!("copy-root/tenant/{}", fallback.id))
                .try_collect::<Vec<_>>()
                .await?;
            assert_eq!(files.len(), 4);
            // A fresh disk's bucket policy remains the default without an explicit visibility adapter.
            let mut private = MediaLibrary::new();
            private.config.disk = "s3".into();
            private.path_generator(DefaultPathGenerator {
                prefix: "copy-root/tenant".into(),
            });
            private.register_conversion("article", conversion("stable"));
            let copy = private
                .copy_with_conversions(source.id, &owner, "photos", None, None)
                .await?;
            let response = http
                .get(
                    storage::disk("s3")?
                        .url(&copy.generated_conversions["stable"])
                        .await?,
                )
                .send()
                .await?;
            assert_eq!(response.status(), 403);
            Ok::<_, laravel::Error>(())
        })
        .await;
    let objects = client.list_objects_v2().bucket(&bucket).send().await?;
    for object in objects.contents() {
        client
            .delete_object()
            .bucket(&bucket)
            .key(object.key().unwrap())
            .send()
            .await?;
    }
    client.delete_bucket().bucket(&bucket).send().await?;
    result
}
