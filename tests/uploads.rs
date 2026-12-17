mod support;

use futures_util::StreamExt;
use laravel::{db, model::create, storage};
use serde_json::json;
use spatie_medialibrary::{uploads::*, *};

#[test]
fn upload_futures_stay_small_for_nested_transactions() -> laravel::Result<()> {
    fn future_size<F: std::future::Future>(_: impl FnOnce() -> F) -> usize {
        std::mem::size_of::<F>()
    }

    let uploads = TemporaryUploads::<TemporaryUpload>::new(MediaLibrary::new())?;
    let owner = ModelRef::new("article", 1_i64);
    let rules = UploadRules::default();
    let sizes = [
        (
            "create",
            future_size(|| uploads.create("session", "photo.png", &b""[..], "Photo")),
        ),
        (
            "attach",
            future_size(|| uploads.attach("session", &owner, "photos", &[], true, &rules)),
        ),
        (
            "discard",
            future_size(|| uploads.discard("session", uuid::Uuid::nil())),
        ),
        ("prune", future_size(|| uploads.prune())),
    ];
    assert!(
        sizes.iter().all(|(_, bytes)| *bytes < 16 * 1024),
        "{sizes:?}"
    );
    Ok(())
}

#[laravel::test]
async fn public_upload_handlers_support_application_routes_and_url_generation()
-> laravel::Result<()> {
    let app = laravel::Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(service_provider());
        })
        .with_routing(|routing, _| {
            routing.web(|router| {
                router.post("/attachments", upload::<TemporaryUpload>);
                router.post("/attachments/discard", discard::<TemporaryUpload>);
            });
        })
        .create();
    app.scope(async || {
        assert_eq!(
            laravel::url::route(upload::<TemporaryUpload>, ())?,
            "http://localhost/attachments"
        );
        assert_eq!(
            laravel::url::route(discard::<TemporaryUpload>, ())?,
            "http://localhost/attachments/discard"
        );
        Ok(())
    })
    .await
}

// TemporaryUpload, upload controller, prune, and item/group rule scenarios from
// Media Library Pro, exercised through the native ORM, storage and queue.
struct UuidPath;
impl PathGenerator for UuidPath {
    fn directory(&self, media: &Media) -> String {
        media.uuid.to_string()
    }
}

fn item(media: &Media, name: &str, order: i64) -> MediaRequestItem {
    MediaRequestItem {
        uuid: media.uuid,
        name: name.into(),
        order,
        custom_properties: json!({"caption": "a & b"}),
    }
}

struct BrokenPreview;
impl ImageProcessor for BrokenPreview {
    fn supports(&self, _: &str) -> bool {
        true
    }
    fn convert(&self, _: &[u8], _: &str, _: &Conversion) -> Result<Vec<u8>> {
        Err(Error::Invalid("preview failed".into()))
    }
}

#[derive(laravel::queue::Queueable)]
struct FailingPreviewJob {
    id: i64,
    conversion: Conversion,
}

#[laravel::queue::job(name = "test.failing-preview")]
impl FailingPreviewJob {
    async fn handle(
        self,
        library: laravel::container::Inject<MediaLibrary>,
    ) -> laravel::Result<()> {
        library
            .perform_conversion(self.id, &self.conversion)
            .await?;
        Err(Error::Invalid("custom job failed after storing preview".into()).into())
    }
}

#[tokio::test]
async fn failed_preview_rejects_upload_without_rows_or_originals() -> laravel::Result<()> {
    let root = tempfile::tempdir()?;
    let app = support::application(root.path());
    support::migrate(&app).await;
    app.scope(async || {
        for (failed_job, reason) in [
            (false, "preview failed"),
            (true, "custom job failed after storing preview"),
        ] {
            let mut library = MediaLibrary::new();
            if failed_job {
                library.conversion_job(|id, conversion| FailingPreviewJob { id, conversion });
            } else {
                library.image_processor(BrokenPreview);
            }
            let mut uploads = TemporaryUploads::<TemporaryUpload>::new(library)?;
            uploads.preview = uploads.preview.map(|preview| preview.non_optimized());
            let result = uploads
                .create("session", "test.png", support::image().as_slice(), "Test")
                .await;
            assert!(
                matches!(result, Err(Error::Rejected(ref message)) if message.contains(reason)),
                "{result:?}"
            );
            assert_eq!(TemporaryUpload::query().count().await?, 0);
            assert_eq!(MediaRecord::query().count().await?, 0);
            assert!(
                storage::disk("public")?
                    .all_files("")
                    .next()
                    .await
                    .is_none()
            );
        }
        Ok(())
    })
    .await
}

#[laravel::model::model(table = "alternate_uploads", hooks)]
pub struct AlternateUpload {
    pub id: i64,
    pub session: String,
    pub token: Option<String>,
    pub media: Option<i64>,
    pub uploaded: i64,
    pub credit: String,
}

impl laravel::model::Hooks for AlternateUpload {
    async fn creating(draft: &mut laravel::model::Draft<Self>) -> laravel::Result<()> {
        draft.set(Self::credit, "native creating hook".to_owned());
        Ok(())
    }
}

impl TemporaryUploadModel for AlternateUpload {
    const SESSION: laravel::model::Column<Self, String> = Self::session;
    const UUID: laravel::model::Column<Self, Option<String>> = Self::token;
    const MEDIA_ID: laravel::model::Column<Self, Option<i64>> = Self::media;
    const CREATED_AT: laravel::model::Column<Self, i64> = Self::uploaded;
    fn upload_query() -> db::Builder<Self> {
        Self::query()
    }
}

#[tokio::test]
async fn custom_upload_models_and_outer_rollback_preserve_claims() -> laravel::Result<()> {
    let root = tempfile::tempdir()?;
    let app = support::application(root.path());
    support::migrate(&app).await;
    let attached = app
        .scope(async || {
            db::transaction(async |tx| {
                tx.schema()
                    .create("alternate_uploads", |table| {
                        table.id();
                        table.string("session");
                        table.string("token").nullable().unique();
                        table.big_integer("media").nullable();
                        table.big_integer("uploaded");
                        table.string("credit");
                    })
                    .await
            })
            .await?;
            let article = create!(support::Article {
                title: "Custom uploads"
            })
            .await?;
            let owner = article.media_owner()?;
            let mut library = MediaLibrary::new();
            library.path_generator(UuidPath);
            let mut uploads = TemporaryUploads::<AlternateUpload>::new(library)?;
            uploads.preview = None;
            uploads.disk = Some("conversions".into());
            let media = uploads
                .create("session", "test.png", support::image().as_slice(), "Custom")
                .await?;
            assert_eq!(media.disk, "conversions");
            assert_eq!(
                AlternateUpload::query().first().await?.unwrap().credit,
                "native creating hook"
            );
            let items = [item(&media, "Attached", 1)];
            let rollback: laravel::Result<()> = db::transaction(async |_| {
                uploads
                    .attach(
                        "session",
                        &owner,
                        "photos",
                        &items,
                        true,
                        &UploadRules::default(),
                    )
                    .await?;
                Err(Error::Invalid("roll back owner save".into()).into())
            })
            .await;
            assert!(rollback.is_err());
            assert_eq!(AlternateUpload::query().count().await?, 1);
            assert!(
                uploads
                    .library
                    .get_media(&owner, "photos")
                    .await?
                    .is_empty()
            );
            assert_eq!(
                uploads.library.download(&media, "").await?.bytes,
                support::image()
            );
            let attached = uploads
                .attach(
                    "session",
                    &owner,
                    "photos",
                    &items,
                    true,
                    &UploadRules::default(),
                )
                .await?;
            assert_eq!(attached[0].uuid, media.uuid);
            assert!(
                attached[0]
                    .original_path
                    .starts_with(&format!("{}/", media.uuid))
            );
            assert_ne!(attached[0].original_path, media.original_path);
            assert_eq!(AlternateUpload::query().count().await?, 0);
            assert_eq!(TemporaryUpload::query().count().await?, 0);
            Ok::<_, laravel::Error>(attached.into_iter().next().unwrap())
        })
        .await?;
    support::work(&app).await;
    app.scope(async || {
        assert_eq!(
            MediaLibrary::new().download(&attached, "").await?.bytes,
            support::image()
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn upload_rules_enforce_inclusive_file_and_collection_boundaries() -> laravel::Result<()> {
    let root = tempfile::tempdir()?;
    let app = support::application(root.path());
    support::migrate(&app).await;
    app.scope(async || {
        let mut uploads = TemporaryUploads::<TemporaryUpload>::new(MediaLibrary::new())?;
        uploads.preview = None;
        uploads.rules.width = Some(97..=100);
        assert!(
            uploads
                .create("session", "test.png", support::image().as_slice(), "Test")
                .await
                .is_err()
        );
        assert_eq!(TemporaryUpload::query().count().await?, 0);
        uploads.rules.width = Some(96..=96);
        uploads.rules.height = Some(32..=32);
        let media = uploads
            .create("session", "test.png", support::image().as_slice(), "")
            .await?;
        assert_eq!(media.name, "test");
        let size = media.size;
        let owner = ModelRef::new("Article", 123);
        let items = [item(&media, "Test", 1)];
        for rejected in [
            UploadRules {
                items: 2..=3,
                ..UploadRules::default()
            },
            UploadRules {
                items: 0..=0,
                ..UploadRules::default()
            },
            UploadRules {
                item_bytes: size + 1..=size + 10,
                ..UploadRules::default()
            },
            UploadRules {
                item_bytes: 0..=size - 1,
                ..UploadRules::default()
            },
            UploadRules {
                total_bytes: size + 1..=size + 10,
                ..UploadRules::default()
            },
            UploadRules {
                total_bytes: 0..=size - 1,
                ..UploadRules::default()
            },
            UploadRules {
                mime_types: vec!["image/jpeg".into()],
                ..UploadRules::default()
            },
            UploadRules {
                extensions: vec!["jpg".into()],
                ..UploadRules::default()
            },
            UploadRules {
                width: Some(1..=95),
                ..UploadRules::default()
            },
            UploadRules {
                height: Some(33..=40),
                ..UploadRules::default()
            },
            UploadRules {
                height: Some(1..=31),
                ..UploadRules::default()
            },
        ] {
            assert!(
                matches!(
                    uploads
                        .attach("session", &owner, "photos", &items, true, &rejected)
                        .await,
                    Err(Error::Rejected(_))
                ),
                "{rejected:?}"
            );
            assert_eq!(TemporaryUpload::query().count().await?, 1);
            assert!(
                uploads
                    .library
                    .get_media(&owner, "photos")
                    .await?
                    .is_empty()
            );
        }
        let exact = UploadRules {
            items: 1..=1,
            item_bytes: size..=size,
            total_bytes: size..=size,
            width: Some(96..=96),
            height: Some(32..=32),
            ..UploadRules::default()
        };
        assert_eq!(
            uploads
                .attach("session", &owner, "photos", &items, true, &exact)
                .await?
                .len(),
            1
        );
        Ok(())
    })
    .await
}

#[tokio::test]
async fn temporary_uploads_attach_sync_validate_session_and_prune() -> laravel::Result<()> {
    let root = tempfile::tempdir()?;
    let app = support::application(root.path());
    support::migrate(&app).await;
    let old_path = app
        .scope(async || {
            let article = create!(support::Article { title: "Uploads" }).await?;
            let other = create!(support::Article { title: "Other" }).await?;
            let owner = article.media_owner()?;
            let mut library = MediaLibrary::new();
            library.register_model(&article)?;
            let mut uploads = TemporaryUploads::<TemporaryUpload>::new(library)?;
            uploads.preview = Some(
                Conversion::new("preview")
                    .fit(Fit::Crop, 30, 30)
                    .non_queued()
                    .non_optimized(),
            );
            let a = uploads
                .create(
                    "session-a",
                    "first.png",
                    support::image().as_slice(),
                    "First",
                )
                .await?;
            assert_eq!(
                image::load_from_memory(&uploads.library.download(&a, "preview").await?.bytes)?
                    .width(),
                30
            );
            let b = uploads
                .create(
                    "session-a",
                    "second.png",
                    support::image().as_slice(),
                    "Second",
                )
                .await?;
            assert_eq!(TemporaryUpload::query().count().await?, 2);
            let a_item = item(&a, "Renamed", 3);
            let b_item = item(&b, "Second", 1);
            let rules = UploadRules {
                items: 1..=2,
                width: Some(96..=96),
                height: Some(32..=32),
                ..UploadRules::default()
            };
            assert!(matches!(
                uploads
                    .attach(
                        "session-b",
                        &owner,
                        "photos",
                        std::slice::from_ref(&a_item),
                        true,
                        &rules
                    )
                    .await,
                Err(Error::Rejected(_))
            ));
            assert!(matches!(
                uploads.discard("session-b", a.uuid).await,
                Err(Error::Rejected(_))
            ));
            assert_eq!(TemporaryUpload::query().count().await?, 2);
            assert!(
                uploads
                    .attach(
                        "session-a",
                        &owner,
                        "photos",
                        &[a_item.clone(), a_item.clone()],
                        true,
                        &rules
                    )
                    .await
                    .is_err()
            );
            let too_small = UploadRules {
                item_bytes: 1..=10,
                ..rules.clone()
            };
            assert!(
                uploads
                    .attach(
                        "session-a",
                        &owner,
                        "photos",
                        std::slice::from_ref(&a_item),
                        true,
                        &too_small
                    )
                    .await
                    .is_err()
            );
            let wrong_dimensions = UploadRules {
                width: Some(97..=100),
                ..rules.clone()
            };
            assert!(
                uploads
                    .attach(
                        "session-a",
                        &owner,
                        "photos",
                        std::slice::from_ref(&a_item),
                        true,
                        &wrong_dimensions
                    )
                    .await
                    .is_err()
            );
            let attached = uploads
                .attach(
                    "session-a",
                    &owner,
                    "photos",
                    std::slice::from_ref(&a_item),
                    false,
                    &rules,
                )
                .await?;
            assert_eq!(attached[0].uuid, a.uuid);
            assert_eq!(attached[0].name, "Renamed");
            assert_eq!(attached[0].custom_properties["caption"], "a & b");
            assert_eq!(attached[0].order_column, 3);
            assert_eq!(
                uploads.library.download(&attached[0], "").await?.bytes,
                support::image()
            );
            assert_eq!(TemporaryUpload::query().count().await?, 1);
            assert!(
                uploads
                    .attach(
                        "session-a",
                        &other.media_owner()?,
                        "photos",
                        std::slice::from_ref(&a_item),
                        false,
                        &rules
                    )
                    .await
                    .is_err()
            );
            uploads
                .attach(
                    "session-a",
                    &owner,
                    "photos",
                    std::slice::from_ref(&b_item),
                    false,
                    &rules,
                )
                .await?;
            assert_eq!(uploads.library.get_media(&owner, "photos").await?.len(), 2);
            let updated = uploads
                .attach(
                    "session-a",
                    &owner,
                    "photos",
                    &[a_item.clone(), b_item.clone()],
                    true,
                    &rules,
                )
                .await?;
            assert_eq!(
                updated.iter().map(|media| media.uuid).collect::<Vec<_>>(),
                [b.uuid, a.uuid]
            );
            uploads
                .attach("session-a", &owner, "photos", &[b_item], true, &rules)
                .await?;
            assert_eq!(uploads.library.get_media(&owner, "photos").await?.len(), 1);
            assert!(uploads.library.find(updated[1].id).await.is_err());
            assert!(
                uploads
                    .create(
                        "session-a",
                        "photo.html",
                        support::image().as_slice(),
                        "bad"
                    )
                    .await
                    .is_err()
            );
            assert!(
                uploads
                    .create(
                        "session-a",
                        "photo.png",
                        b"<html>not a photo</html>".as_slice(),
                        "bad"
                    )
                    .await
                    .is_err()
            );
            let old = uploads
                .create("session-a", "old.png", support::image().as_slice(), "Old")
                .await?;
            let fresh = uploads
                .create(
                    "session-a",
                    "fresh.png",
                    support::image().as_slice(),
                    "Fresh",
                )
                .await?;
            TemporaryUpload::query()
                .filter(TemporaryUpload::uuid.eq(old.uuid.to_string()))
                .update_values(db::Values::new().set(
                    "uploaded_at",
                    laravel::now().timestamp().as_second() - 86_400,
                ))
                .await?;
            assert!(
                uploads
                    .attach(
                        "session-a",
                        &owner,
                        "photos",
                        &[item(&old, "Expired", 1)],
                        false,
                        &rules
                    )
                    .await
                    .is_err()
            );
            assert_eq!(uploads.prune().await?, 1);
            assert!(uploads.library.find(old.id).await.is_err());
            assert!(uploads.library.find(fresh.id).await.is_ok());
            uploads.discard("session-a", fresh.uuid).await?;
            assert_eq!(TemporaryUpload::query().count().await?, 0);
            // File removal waits for the real worker, not the SQL transaction.
            assert!(storage::disk("public")?.exists(&old.original_path).await?);
            Ok::<_, laravel::Error>(old.original_path)
        })
        .await?;
    support::work(&app).await;
    app.scope(async || {
        assert!(!storage::disk("public")?.exists(&old_path).await?);
        Ok(())
    })
    .await
}
