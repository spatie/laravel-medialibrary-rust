mod support;

use futures_util::{TryStreamExt, future::BoxFuture};
use laravel::{
    Application,
    config::{database::ConnectionConfig, filesystems::LocalDisk},
    container::Inject,
    db, storage,
    testing::MakesHttpRequests,
};
use serde_json::json;
use spatie_medialibrary::*;
use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, RwLock},
};

struct DynamicDiskProvider {
    root: PathBuf,
    active: RwLock<BTreeMap<String, String>>,
    prefixes: BTreeMap<String, String>,
}

impl DynamicDiskProvider {
    fn new(root: PathBuf) -> Self {
        Self {
            root,
            active: RwLock::new(BTreeMap::new()),
            prefixes: BTreeMap::new(),
        }
    }

    fn set_active(&self, logical: &str, concrete: &str) {
        self.active
            .write()
            .unwrap()
            .insert(logical.into(), concrete.into());
    }

    fn with_prefix(mut self, concrete: &str, prefix: &str) -> Self {
        self.prefixes.insert(concrete.into(), prefix.into());
        self
    }

    fn build_disk(&self, concrete: &str) -> Result<ResolvedDisk> {
        let mount = format!("/dynamic-{concrete}");
        let disk = storage::build(
            LocalDisk::new(self.root.join(concrete))
                .mount(&mount)
                .public(),
        )?;
        Ok(match self.prefixes.get(concrete) {
            Some(prefix) => ResolvedDisk::with_prefix(disk, prefix),
            None => ResolvedDisk::new(disk),
        })
    }
}

impl DiskProvider for DynamicDiskProvider {
    fn pin<'a>(&'a self, name: &'a str) -> BoxFuture<'a, Result<String>> {
        let pinned = self
            .active
            .read()
            .unwrap()
            .get(name)
            .cloned()
            .unwrap_or_else(|| name.to_owned());
        Box::pin(async move { Ok(pinned) })
    }

    fn resolve<'a>(&'a self, name: &'a str) -> BoxFuture<'a, Result<ResolvedDisk>> {
        let concrete = self
            .active
            .read()
            .unwrap()
            .get(name)
            .cloned()
            .unwrap_or_else(|| name.to_owned());
        let resolved = self.build_disk(&concrete);
        Box::pin(async move { resolved })
    }
}

struct SharedProvider(Arc<DynamicDiskProvider>);

impl DiskProvider for SharedProvider {
    fn pin<'a>(&'a self, name: &'a str) -> BoxFuture<'a, Result<String>> {
        self.0.pin(name)
    }

    fn resolve<'a>(&'a self, name: &'a str) -> BoxFuture<'a, Result<ResolvedDisk>> {
        self.0.resolve(name)
    }
}

struct DynamicUrlGenerator;

impl UrlGenerator for DynamicUrlGenerator {
    fn url(&self, disk: &str, path: &str, _version: Option<u64>) -> Result<String> {
        Ok(format!("/dynamic-{disk}/{path}"))
    }

    fn temporary_url(&self, disk: &str, path: &str, expires_at: u64) -> Result<String> {
        Ok(format!(
            "/dynamic-{disk}/{path}?expires={expires_at}&signature=ok"
        ))
    }

    fn responsive_image_temporary_url(
        &self,
        disk: &str,
        path: &str,
        expires_at: u64,
        _options: &[(&str, &str)],
    ) -> Option<Result<String>> {
        Some(self.temporary_url(disk, path, expires_at))
    }
}

struct RecordingVisibility(Arc<Mutex<Vec<(String, String)>>>);

impl UploadVisibility for RecordingVisibility {
    fn apply<'a>(&'a self, disk: &'a str, path: &'a str) -> BoxFuture<'a, Result<()>> {
        self.0
            .lock()
            .unwrap()
            .push((disk.to_owned(), path.to_owned()));
        Box::pin(async { Ok(()) })
    }
}

struct FixedWidths;
impl WidthCalculator for FixedWidths {
    fn widths(&self, _file_size: u64, width: u32, _height: u32) -> Vec<u32> {
        vec![width, (width / 2).max(1)]
    }
}

struct PhpFolderPathGenerator;
impl PathGenerator for PhpFolderPathGenerator {
    fn directory(&self, media: &Media) -> String {
        match media
            .get_custom_property("folder")
            .and_then(serde_json::Value::as_str)
        {
            Some(folder) if !folder.is_empty() => {
                format!("{}/{}", folder.trim_matches('/'), media.id)
            }
            _ => media.id.to_string(),
        }
    }
}

fn app_with_library(root: &Path, library: MediaLibrary, php_table: bool) -> Application {
    let root = root.to_owned();
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(move |providers| {
            if php_table {
                providers.add(service_provider().without_migrations());
            } else {
                providers.add(service_provider());
            }
        })
        .with_config(move |config, _| {
            let path = root.join("database.sqlite");
            let mut connection =
                ConnectionConfig::new(format!("sqlite://{}?mode=rwc", path.display()));
            connection.max_connections = 1;
            config.database.default = "primary".into();
            config.database.add_connection("primary", connection);
            config.queue.default = "database".into();
        })
        .with_services(move |services| {
            services.instance(library);
            services.migrations().add(support::migrations());
        })
        .with_events(|events, _| {
            events.listen_at_dispatch(
                async |event: laravel::event::Event<ConversionWillStart>,
                       library: Inject<MediaLibrary>| {
                    let media = &event.media;
                    match media
                        .get_custom_property("during_conversion")
                        .and_then(serde_json::Value::as_str)
                    {
                        Some("delete") => library.delete_media(media.id).await?,
                        Some("disk") if media.conversions_disk == "disk-v1" => {
                            let id = media.id;
                            db::query!(
                                "UPDATE media SET conversions_disk = 'disk-v2' WHERE id = {id}"
                            )
                            .statement()
                            .await?;
                        }
                        _ => {}
                    }
                    Ok::<_, laravel::Error>(())
                },
            );
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.get("/download", |library: Inject<MediaLibrary>| async move {
                    let media = library.find(1).await?;
                    Ok::<_, laravel::Error>(library.response_async(&media, "", false).await?)
                });
                route.get("/inline", |library: Inject<MediaLibrary>| async move {
                    let media = library.find(1).await?;
                    Ok::<_, laravel::Error>(library.response_async(&media, "", true).await?)
                });
            });
        })
        .create()
}

async fn create_php_media_table() -> laravel::Result<()> {
    db::transaction(async |tx| {
        tx.schema()
            .create("media", |table| {
                table.id();
                table.string("model_type");
                table.big_integer("model_id");
                table.string("uuid").nullable();
                table.string("collection_name");
                table.string("name");
                table.string("file_name");
                table.string("mime_type").nullable();
                table.string("disk");
                table.string("conversions_disk").nullable();
                table.big_integer("size");
                table.json("manipulations");
                table.json("custom_properties");
                table.json("generated_conversions");
                table.json("responsive_images");
                table.big_integer("order_column").nullable();
                table.timestamp("created_at").nullable();
                table.timestamp("updated_at").nullable();
            })
            .await
    })
    .await
}

#[tokio::test]
async fn concurrent_contexts_keep_disk_and_prefix_resolution_isolated() -> laravel::Result<()> {
    let root_a = tempfile::tempdir()?;
    let root_b = tempfile::tempdir()?;

    let provider_a = Arc::new(
        DynamicDiskProvider::new(root_a.path().to_path_buf()).with_prefix("tenant-a", "alpha"),
    );
    provider_a.set_active("media", "tenant-a");

    let provider_b = Arc::new(
        DynamicDiskProvider::new(root_b.path().to_path_buf()).with_prefix("tenant-b", "beta"),
    );
    provider_b.set_active("media", "tenant-b");

    let mut lib_a = MediaLibrary::new();
    lib_a.config.disk = "media".into();
    lib_a.config.responsive_images_scheduling = Scheduling::Immediate;
    lib_a.width_calculator(FixedWidths);
    lib_a
        .disk_provider(SharedProvider(provider_a))
        .url_generator(DynamicUrlGenerator);
    lib_a.register_conversion(
        "article",
        Conversion::new("thumb")
            .width(24)
            .non_queued()
            .non_optimized(),
    );

    let mut lib_b = MediaLibrary::new();
    lib_b.config.disk = "media".into();
    lib_b.config.responsive_images_scheduling = Scheduling::Immediate;
    lib_b.width_calculator(FixedWidths);
    lib_b
        .disk_provider(SharedProvider(provider_b))
        .url_generator(DynamicUrlGenerator);
    lib_b.register_conversion(
        "article",
        Conversion::new("thumb")
            .width(24)
            .non_queued()
            .non_optimized(),
    );

    let app_a = app_with_library(root_a.path(), lib_a, false);
    let app_b = app_with_library(root_b.path(), lib_b, false);
    support::migrate(&app_a).await;
    support::migrate(&app_b).await;

    let run_a = app_a.scope(async || {
        let library = laravel::resolve::<MediaLibrary>().await?;
        let media = library
            .add_media_from_bytes(&ModelRef::new("article", 1), "photo.png", support::image())
            .with_responsive_images()
            .to_media_collection("photos", None)
            .await?;
        assert_eq!(media.disk, "tenant-a");
        assert_eq!(media.conversions_disk, "tenant-a");
        assert!(!media.original_path.starts_with("alpha/"));
        assert!(
            root_a
                .path()
                .join("tenant-a/alpha")
                .join(&media.original_path)
                .exists()
        );
        assert!(!root_a.path().join("tenant-a/alpha/alpha").exists());
        let url = library.get_url(&media, "").await?;
        assert!(url.contains("/dynamic-tenant-a/alpha/"));
        assert!(!url.contains("alpha/alpha"));
        assert!(library.conversion_exists(&media, "thumb").await?);
        assert!(library.responsive_images_exist(&media, "").await?);
        Ok::<_, laravel::Error>(media)
    });

    let run_b = app_b.scope(async || {
        let library = laravel::resolve::<MediaLibrary>().await?;
        let media = library
            .add_media_from_bytes(&ModelRef::new("article", 1), "photo.png", support::image())
            .with_responsive_images()
            .to_media_collection("photos", None)
            .await?;
        assert_eq!(media.disk, "tenant-b");
        assert_eq!(media.conversions_disk, "tenant-b");
        assert!(!media.original_path.starts_with("beta/"));
        assert!(
            root_b
                .path()
                .join("tenant-b/beta")
                .join(&media.original_path)
                .exists()
        );
        assert!(!root_b.path().join("tenant-b/beta/beta").exists());
        let url = library.get_url(&media, "").await?;
        assert!(url.contains("/dynamic-tenant-b/beta/"));
        assert!(!url.contains("beta/beta"));
        assert!(library.conversion_exists(&media, "thumb").await?);
        assert!(library.responsive_images_exist(&media, "").await?);
        Ok::<_, laravel::Error>(media)
    });

    let (res_a, res_b) = tokio::join!(run_a, run_b);
    res_a?;
    res_b?;
    Ok(())
}

#[tokio::test]
async fn pinning_preserves_old_media_across_default_changes_copy_move_rename_visibility_and_clean()
-> laravel::Result<()> {
    let root = tempfile::tempdir()?;
    let provider = Arc::new(
        DynamicDiskProvider::new(root.path().to_path_buf())
            .with_prefix("disk-v1", "v1")
            .with_prefix("conv-v1", "v1-conv")
            .with_prefix("disk-v2", "v2")
            .with_prefix("conv-v2", "v2-conv"),
    );
    provider.set_active("media", "disk-v1");
    provider.set_active("conversions", "conv-v1");

    let visibility_calls = Arc::new(Mutex::new(Vec::new()));

    let mut library = MediaLibrary::new();
    library.config.disk = "media".into();
    library.config.conversions_disk = Some("conversions".into());
    library.config.responsive_images_scheduling = Scheduling::Immediate;
    library.width_calculator(FixedWidths);
    library
        .disk_provider(SharedProvider(provider.clone()))
        .url_generator(DynamicUrlGenerator);
    library.upload_visibility(RecordingVisibility(visibility_calls.clone()));
    library.register_conversion(
        "article",
        Conversion::new("thumb")
            .width(24)
            .with_responsive_images()
            .non_queued()
            .non_optimized(),
    );

    let app = app_with_library(root.path(), library, false);
    support::migrate(&app).await;

    let (moved_old_path, newer_path) = app
        .scope(async || {
            let library = laravel::resolve::<MediaLibrary>().await?;
            let owner = ModelRef::new("article", 1);

            let old = library
                .add_media_from_bytes(&owner, "first.png", support::image())
                .with_responsive_images()
                .to_media_collection("photos", None)
                .await?;
            assert_eq!(old.disk, "disk-v1");
            assert_eq!(old.conversions_disk, "conv-v1");
            assert!(
                root.path()
                    .join("disk-v1/v1")
                    .join(&old.original_path)
                    .exists()
            );
            assert!(
                root.path()
                    .join("conv-v1/v1-conv")
                    .join(library.get_path(&old, "thumb")?.1)
                    .exists()
            );

            // Visibility hook must have received the pinned disk name and single-prefixed key.
            {
                let recorded = visibility_calls.lock().unwrap();
                assert!(
                    recorded.iter().any(|(d, p)| {
                        d == "disk-v1" && p == &format!("v1/{}", old.original_path)
                    })
                );
                assert!(recorded.iter().any(|(d, p)| {
                    d == "conv-v1"
                        && p.starts_with("v1-conv/")
                        && !p.starts_with("v1-conv/v1-conv/")
                }));
            }

            // Switch the active default disks for new uploads.
            provider.set_active("media", "disk-v2");
            provider.set_active("conversions", "conv-v2");

            let newer = library
                .add_media_from_bytes(&owner, "second.png", support::image())
                .to_media_collection("photos", None)
                .await?;
            assert_eq!(newer.disk, "disk-v2");
            assert_eq!(newer.conversions_disk, "conv-v2");
            assert!(
                root.path()
                    .join("disk-v2/v2")
                    .join(&newer.original_path)
                    .exists()
            );

            // Old media must still read, stream, build URLs/temporary URLs, regenerate, and rename on v1.
            assert_eq!(library.download(&old, "").await?.bytes, support::image());
            let mut streamed = library.stream(&old, "").await?;
            let mut streamed_bytes = Vec::new();
            while let Some(chunk) = streamed.stream.try_next().await? {
                streamed_bytes.extend_from_slice(&chunk);
            }
            assert_eq!(streamed_bytes, support::image());

            let old_url = library.get_url(&old, "").await?;
            assert!(old_url.contains("/dynamic-disk-v1/v1/"));
            let old_temp_url = library.get_temporary_url(&old, "", 4_102_444_800).await?;
            assert!(old_temp_url.contains("signature="));
            let resp_temp_urls = library
                .get_responsive_image_temporary_urls(&old, "thumb", Some(4_102_444_800), &[])
                .await?;
            assert!(!resp_temp_urls.is_empty());
            assert!(resp_temp_urls.iter().all(|u| u.contains("signature=")));

            library.regenerate(old.id, &["thumb"], false).await?;
            let refreshed_old = library.find(old.id).await?;
            assert_eq!(refreshed_old.disk, "disk-v1");
            assert_eq!(refreshed_old.conversions_disk, "conv-v1");
            assert!(library.conversion_exists(&refreshed_old, "thumb").await?);

            let renamed = library.rename_media(old.id, "renamed.png").await?;
            assert_eq!(renamed.disk, "disk-v1");
            assert!(
                root.path()
                    .join("disk-v1/v1")
                    .join(&renamed.original_path)
                    .exists()
            );
            assert!(
                !root
                    .path()
                    .join("disk-v1/v1")
                    .join(&old.original_path)
                    .exists()
            );

            // Copying from v1 under the v2 default pins the copy to v2.
            let copied = library
                .copy_to(renamed.id, &ModelRef::new("article", 2), "photos", None)
                .await?;
            assert_eq!(copied.disk, "disk-v2");
            assert_eq!(copied.conversions_disk, "conv-v2");
            assert!(
                root.path()
                    .join("disk-v2/v2")
                    .join(&copied.original_path)
                    .exists()
            );

            // Moving from v1 pins the moved record to v2 and cleans up v1 after worker runs.
            let moved = library
                .move_media(renamed.id, &ModelRef::new("article", 3), "photos", None)
                .await?;
            assert_eq!(moved.disk, "disk-v2");
            assert_eq!(moved.conversions_disk, "conv-v2");
            Ok::<_, laravel::Error>((renamed.original_path, newer.original_path))
        })
        .await?;

    support::work(&app).await;
    assert!(
        !root
            .path()
            .join("disk-v1/v1")
            .join(&moved_old_path)
            .exists()
    );

    app.scope(async || {
        let library = laravel::resolve::<MediaLibrary>().await?;
        let orphan_path = root.path().join("disk-v2/v2/999/orphan.txt");
        std::fs::create_dir_all(orphan_path.parent().unwrap())?;
        std::fs::write(&orphan_path, b"orphan")?;
        let report = library.clean_unreferenced("disk-v2", "999", false).await?;
        assert_eq!(report.processed, 1);
        assert!(!orphan_path.exists());
        assert!(root.path().join("disk-v2/v2").join(&newer_path).exists());
        Ok::<_, laravel::Error>(())
    })
    .await?;

    Ok(())
}

#[tokio::test]
async fn response_async_and_attachment_async_use_provider_and_sync_methods_do_not_bypass()
-> laravel::Result<()> {
    let root = tempfile::tempdir()?;
    let provider = Arc::new(
        DynamicDiskProvider::new(root.path().to_path_buf()).with_prefix("dyn-a", "nested"),
    );
    provider.set_active("media", "dyn-a");

    let mut library = MediaLibrary::new();
    library.config.disk = "media".into();
    library.disk_provider(SharedProvider(provider));

    let app = app_with_library(root.path(), library, false);
    support::migrate(&app).await;

    app.scope(async || {
        let library = laravel::resolve::<MediaLibrary>().await?;
        let media = library
            .add_media_from_string(&ModelRef::new("article", 1), "dynamic payload")
            .using_file_name("report.txt")
            .to_media_collection("docs", None)
            .await?;

        // Sync methods must fail loudly rather than silently bypassing DiskProvider.
        assert!(matches!(
            library.response(&media, "", false),
            Err(Error::Invalid(_))
        ));
        assert!(matches!(
            library.attachment(&media, ""),
            Err(Error::Invalid(_))
        ));

        // Async attachment reads through the same resolved disk + prefix.
        let attachment = library.attachment_async(&media, "").await?;
        assert_eq!(attachment.bytes().await?.as_ref(), b"dynamic payload");
        assert_eq!(attachment.file_name(), "report.txt");
        assert_eq!(attachment.mime_type(), "text/plain");
        Ok::<_, laravel::Error>(())
    })
    .await?;

    let download = app.get("/download").await;
    download
        .assert_ok()
        .assert_download("report.txt")
        .assert_header("content-type", "text/plain");
    assert_eq!(download.text(), "dynamic payload");

    let inline = app.get("/inline").await;
    inline
        .assert_ok()
        .assert_header("content-type", "text/plain");
    assert_eq!(inline.text(), "dynamic payload");

    Ok(())
}

#[tokio::test]
async fn queued_conversion_and_cleanup_resolve_pinned_disks_after_worker_restart()
-> laravel::Result<()> {
    let root = tempfile::tempdir()?;
    let storage_root = root.path().join("storage");

    let make_app = |active_default: &str| {
        let provider = Arc::new(
            DynamicDiskProvider::new(storage_root.clone())
                .with_prefix("tenant-a", "a")
                .with_prefix("tenant-b", "b")
                .with_prefix("tenant-c", "c"),
        );
        provider.set_active("media", active_default);

        let mut library = MediaLibrary::new();
        library.config.disk = "media".into();
        library.disk_provider(SharedProvider(provider));
        library.register_conversion(
            "article",
            Conversion::new("thumb").width(24).non_optimized(),
        );
        app_with_library(root.path(), library, false)
    };

    // App 1: add media under tenant-a (conversion is queued, not yet run).
    let app1 = make_app("tenant-a");
    support::migrate(&app1).await;
    let media_id = app1
        .scope(async || {
            let library = laravel::resolve::<MediaLibrary>().await?;
            let media = library
                .add_media_from_bytes(&ModelRef::new("article", 1), "photo.png", support::image())
                .to_media_collection("photos", None)
                .await?;
            assert_eq!(media.disk, "tenant-a");
            assert_eq!(media.conversions_disk, "tenant-a");
            assert!(!media.has_generated_conversion("thumb"));
            Ok::<_, laravel::Error>(media.id)
        })
        .await?;
    drop(app1);

    // App 2 (worker restart with different default): run queued conversion, then delete media.
    let app2 = make_app("tenant-b");
    support::work(&app2).await;
    let (original_path, conversion_path) = app2
        .scope(async || {
            let library = laravel::resolve::<MediaLibrary>().await?;
            let media = library.find(media_id).await?;
            assert!(media.has_generated_conversion("thumb"));
            let conv_path = library.get_path(&media, "thumb")?.1.to_owned();
            assert!(storage_root.join("tenant-a/a").join(&conv_path).exists());
            assert!(!storage_root.join("tenant-b").exists());

            library.delete_media(media.id).await?;
            Ok::<_, laravel::Error>((media.original_path, conv_path))
        })
        .await?;
    drop(app2);

    // App 3 (another worker restart with a third default): run queued cleanup.
    let app3 = make_app("tenant-c");
    support::work(&app3).await;
    assert!(
        !storage_root
            .join("tenant-a/a")
            .join(&original_path)
            .exists()
    );
    assert!(
        !storage_root
            .join("tenant-a/a")
            .join(&conversion_path)
            .exists()
    );

    Ok(())
}

#[tokio::test]
async fn php_table_mode_works_with_pinned_disks_and_derived_paths_without_extra_columns()
-> laravel::Result<()> {
    let root = tempfile::tempdir()?;
    let provider = Arc::new(
        DynamicDiskProvider::new(root.path().to_path_buf())
            .with_prefix("php-v1", "shared")
            .with_prefix("php-conv-v1", "shared-conv")
            .with_prefix("php-v2", "shared-v2"),
    );
    provider.set_active("media", "php-v1");
    provider.set_active("conversions", "php-conv-v1");

    let mut library = MediaLibrary::new();
    library.use_php_media_model::<PhpMediaRecord>()?;
    library.config.disk = "media".into();
    library.config.conversions_disk = Some("conversions".into());
    library.config.responsive_images_scheduling = Scheduling::Immediate;
    library.config.tiny_placeholders = false;
    library.width_calculator(FixedWidths);
    library.path_generator(PhpFolderPathGenerator);
    library.disk_provider(SharedProvider(provider.clone()));
    library.register_conversion(
        "article",
        Conversion::new("thumb")
            .width(24)
            .format(OutputFormat::Png)
            .non_queued()
            .non_optimized(),
    );

    let app = app_with_library(root.path(), library, true);
    support::migrate(&app).await;
    app.scope(async || {
        create_php_media_table().await?;
        Ok::<_, laravel::Error>(())
    })
    .await?;

    let expected_original;
    let expected_conversion;
    (expected_original, expected_conversion) = app
        .scope(async || {
            let library = laravel::resolve::<MediaLibrary>().await?;
            let owner = ModelRef::new("article", 7_i64);
            let media = library
                .add_media_from_bytes(&owner, "photo.png", support::image())
                .with_custom_properties(json!({ "folder": "tenant-42" }))
                .with_responsive_images()
                .to_media_collection("photos", None)
                .await?;

            assert_eq!(media.disk, "php-v1");
            assert_eq!(media.conversions_disk, "php-conv-v1");
            // Derived path matches what a matching PHP PathGenerator computes from custom_properties.
            assert_eq!(
                media.original_path,
                format!("tenant-42/{}/photo.png", media.id)
            );
            let conv_path = library.get_path(&media, "thumb")?.1.to_owned();
            assert_eq!(
                conv_path,
                format!("tenant-42/{}/conversions/photo-thumb.png", media.id)
            );
            assert!(
                root.path()
                    .join("php-v1/shared")
                    .join(&media.original_path)
                    .exists()
            );
            assert!(
                root.path()
                    .join("php-conv-v1/shared-conv")
                    .join(&conv_path)
                    .exists()
            );

            // Change the default disk; old PHP-table row still resolves via its pinned disk + derived path.
            provider.set_active("media", "php-v2");
            let loaded = library.find(media.id).await?;
            assert_eq!(loaded.disk, "php-v1");
            assert_eq!(loaded.original_path, media.original_path);
            assert_eq!(library.download(&loaded, "").await?.bytes, support::image());

            let attachment = library.attachment_async(&loaded, "").await?;
            assert_eq!(
                attachment.bytes().await?.as_ref(),
                support::image().as_slice()
            );

            let renamed = library.rename_media(loaded.id, "renamed.png").await?;
            assert_eq!(
                renamed.original_path,
                format!("tenant-42/{}/renamed.png", renamed.id)
            );
            assert!(
                root.path()
                    .join("php-v1/shared")
                    .join(&renamed.original_path)
                    .exists()
            );
            let renamed_conv = library.get_path(&renamed, "thumb")?.1.to_owned();
            assert!(
                root.path()
                    .join("php-conv-v1/shared-conv")
                    .join(&renamed_conv)
                    .exists()
            );

            Ok::<_, laravel::Error>((renamed.original_path, renamed_conv))
        })
        .await?;

    let download = app.get("/download").await;
    download
        .assert_ok()
        .assert_download("renamed.png")
        .assert_header("content-length", &support::image().len().to_string());
    assert_eq!(download.text(), String::from_utf8_lossy(&support::image()));

    // Verify cleanup removes the derived paths on the pinned disks.
    app.scope(async || {
        let library = laravel::resolve::<MediaLibrary>().await?;
        library.delete_media(1).await?;
        Ok::<_, laravel::Error>(())
    })
    .await?;
    support::work(&app).await;
    assert!(
        !root
            .path()
            .join("php-v1/shared")
            .join(&expected_original)
            .exists()
    );
    assert!(
        !root
            .path()
            .join("php-conv-v1/shared-conv")
            .join(&expected_conversion)
            .exists()
    );

    Ok(())
}

#[tokio::test]
async fn invalid_prefix_is_rejected_and_slashes_are_normalized() -> laravel::Result<()> {
    struct UnsafePrefixProvider(PathBuf);
    impl DiskProvider for UnsafePrefixProvider {
        fn resolve<'a>(&'a self, _name: &'a str) -> BoxFuture<'a, Result<ResolvedDisk>> {
            let root = self.0.clone();
            Box::pin(async move {
                let disk = storage::build(LocalDisk::new(root))?;
                Ok(ResolvedDisk {
                    disk,
                    prefix: Some("../escape".into()),
                })
            })
        }
    }

    struct SlashedPrefixProvider(PathBuf);
    impl DiskProvider for SlashedPrefixProvider {
        fn resolve<'a>(&'a self, _name: &'a str) -> BoxFuture<'a, Result<ResolvedDisk>> {
            let root = self.0.clone();
            Box::pin(async move {
                let disk = storage::build(LocalDisk::new(root).mount("/dyn").public())?;
                Ok(ResolvedDisk::with_prefix(disk, "/tenants/acme/"))
            })
        }
    }

    let root = tempfile::tempdir()?;

    let mut unsafe_lib = MediaLibrary::new();
    unsafe_lib.disk_provider(UnsafePrefixProvider(root.path().join("unsafe")));
    let app_unsafe = app_with_library(root.path(), unsafe_lib, false);
    support::migrate(&app_unsafe).await;
    app_unsafe
        .scope(async || {
            let library = laravel::resolve::<MediaLibrary>().await?;
            let err = library
                .add_media_from_string(&ModelRef::new("article", 1), "nope")
                .using_file_name("a.txt")
                .to_media_collection("docs", Some("any"))
                .await
                .unwrap_err();
            assert!(matches!(err, Error::Invalid(_)));
            Ok::<_, laravel::Error>(())
        })
        .await?;

    let mut slashed_lib = MediaLibrary::new();
    slashed_lib
        .disk_provider(SlashedPrefixProvider(root.path().join("slashed")))
        .url_generator(DynamicUrlGenerator);
    let app_slashed = app_with_library(root.path(), slashed_lib, false);
    app_slashed
        .scope(async || {
            let library = laravel::resolve::<MediaLibrary>().await?;
            let media = library
                .add_media_from_string(&ModelRef::new("article", 1), "ok")
                .using_file_name("b.txt")
                .to_media_collection("docs", Some("any"))
                .await?;
            assert!(
                root.path()
                    .join("slashed/tenants/acme")
                    .join(&media.original_path)
                    .exists()
            );
            let url = library.get_url(&media, "").await?;
            assert!(url.contains("/dynamic-any/tenants/acme/"));
            assert!(!url.contains("//tenants"));
            Ok::<_, laravel::Error>(())
        })
        .await?;

    Ok(())
}

#[tokio::test]
async fn native_disk_urls_and_temporary_urls_apply_provider_prefix_once() -> laravel::Result<()> {
    struct PrefixedNamedDiskProvider;
    impl DiskProvider for PrefixedNamedDiskProvider {
        fn resolve<'a>(&'a self, name: &'a str) -> BoxFuture<'a, Result<ResolvedDisk>> {
            let name = name.to_owned();
            Box::pin(async move {
                let disk = storage::disk(&name)?;
                Ok(ResolvedDisk::with_prefix(disk, "tenant-z"))
            })
        }
    }

    let root = tempfile::tempdir()?;
    let mut library = MediaLibrary::new();
    library.config.responsive_images_scheduling = Scheduling::Immediate;
    library.width_calculator(FixedWidths);
    library.disk_provider(PrefixedNamedDiskProvider);
    library.register_conversion(
        "article",
        Conversion::new("thumb")
            .width(24)
            .with_responsive_images()
            .non_queued()
            .non_optimized(),
    );

    let app = support::application_with(root.path(), library, Default::default());
    support::migrate(&app).await;

    app.scope(async || {
        let library = laravel::resolve::<MediaLibrary>().await?;
        let media = library
            .add_media_from_bytes(&ModelRef::new("article", 1), "photo.png", support::image())
            .with_responsive_images()
            .to_media_collection("photos", Some("public"))
            .await?;

        let url = library.get_url(&media, "").await?;
        assert!(url.contains("/media/tenant-z/"), "unexpected url: {url}");
        assert!(
            !url.contains("tenant-z/tenant-z"),
            "double prefix in url: {url}"
        );

        let temp_url = library.get_temporary_url(&media, "", 4_102_444_800).await?;
        assert!(
            temp_url.contains("tenant-z"),
            "missing prefix in temp url: {temp_url}"
        );
        assert!(
            temp_url.contains("signature="),
            "missing signature: {temp_url}"
        );

        let resp_urls = library
            .get_responsive_image_temporary_urls(&media, "thumb", Some(4_102_444_800), &[])
            .await?;
        assert!(!resp_urls.is_empty());
        assert!(
            resp_urls
                .iter()
                .all(|u| u.contains("tenant-z") && !u.contains("tenant-z/tenant-z"))
        );
        Ok::<_, laravel::Error>(())
    })
    .await?;

    Ok(())
}

#[tokio::test]
async fn deleted_media_discards_conversion_output_on_provider_disks() -> laravel::Result<()> {
    for php_table in [false, true] {
        let root = tempfile::tempdir()?;
        let provider =
            DynamicDiskProvider::new(root.path().join("storage")).with_prefix("disk-v1", "tenant");
        let mut library = MediaLibrary::new();
        if php_table {
            library.use_php_media_model::<PhpMediaRecord>()?;
        }
        library.config.disk = "disk-v1".into();
        library.disk_provider(provider);
        let app = app_with_library(root.path(), library.clone(), php_table);
        support::migrate(&app).await;
        app.scope(async || {
            if php_table {
                create_php_media_table().await?;
            }
            let media = library
                .add_media_from_bytes(&ModelRef::new("article", 1), "photo.png", support::image())
                .with_custom_properties(json!({"during_conversion": "delete"}))
                .to_media_collection("photos", None)
                .await?;
            library
                .perform_conversion(
                    media.id,
                    &Conversion::new("thumb").width(24).non_optimized(),
                )
                .await?;
            assert!(matches!(
                library.find(media.id).await,
                Err(Error::NotFound(_))
            ));
            let files = library.clean_unreferenced("disk-v1", "1", true).await?;
            assert_eq!(
                files.processed, 1,
                "only the original should await queued cleanup"
            );
            Ok::<_, laravel::Error>(())
        })
        .await?;
        support::work(&app).await;
    }
    Ok(())
}

#[tokio::test]
async fn php_conversion_retries_when_its_destination_disk_changes() -> laravel::Result<()> {
    let root = tempfile::tempdir()?;
    let provider = DynamicDiskProvider::new(root.path().join("storage"))
        .with_prefix("disk-v1", "old")
        .with_prefix("disk-v2", "new");
    let mut library = MediaLibrary::new();
    library.use_php_media_model::<PhpMediaRecord>()?;
    library.config.disk = "disk-v1".into();
    library.disk_provider(provider);
    let app = app_with_library(root.path(), library.clone(), true);
    support::migrate(&app).await;
    app.scope(async || {
        create_php_media_table().await?;
        let media = library
            .add_media_from_bytes(&ModelRef::new("article", 1), "photo.png", support::image())
            .with_custom_properties(json!({"during_conversion": "disk"}))
            .to_media_collection("photos", None)
            .await?;
        let conversion = Conversion::new("thumb").width(24).non_optimized();
        assert!(matches!(
            library.perform_conversion(media.id, &conversion).await,
            Err(Error::Conflict(_))
        ));
        let media = library.find(media.id).await?;
        assert_eq!(media.conversions_disk, "disk-v2");
        assert!(!media.has_generated_conversion("thumb"));
        library.perform_conversion(media.id, &conversion).await?;
        assert!(
            library
                .conversion_exists(&library.find(media.id).await?, "thumb")
                .await?
        );
        Ok::<_, laravel::Error>(())
    })
    .await?;
    Ok(())
}

#[tokio::test]
async fn responsive_results_keep_edits_and_discard_deleted_or_renamed_sources_on_provider_disks()
-> laravel::Result<()> {
    use std::sync::atomic::{AtomicBool, Ordering};
    struct WriteDuringResponsive {
        armed: Arc<AtomicBool>,
        action: &'static str,
    }
    impl UploadVisibility for WriteDuringResponsive {
        fn apply<'a>(&'a self, _disk: &'a str, path: &'a str) -> BoxFuture<'a, Result<()>> {
            Box::pin(async move {
                if !path.contains("/responsive-images/")
                    || !self.armed.swap(false, Ordering::SeqCst)
                {
                    return Ok(());
                }
                let library = laravel::resolve::<MediaLibrary>().await?;
                match self.action {
                    "delete" => library.delete_media(1).await?,
                    "rename" => {
                        library.rename_media(1, "renamed.png").await?;
                    }
                    _ => {
                        let mut media = library.find(1).await?;
                        media.name = "Edited during responsive generation".into();
                        media.order_column = 17;
                        library.save(&mut media).await?;
                    }
                }
                Ok(())
            })
        }
    }
    for php_table in [false, true] {
        for action in ["edit", "delete", "rename"] {
            let root = tempfile::tempdir()?;
            let provider = DynamicDiskProvider::new(root.path().join("storage"))
                .with_prefix("disk-v1", "tenant");
            let armed = Arc::new(AtomicBool::new(false));
            let mut library = MediaLibrary::new();
            if php_table {
                library.use_php_media_model::<PhpMediaRecord>()?;
            }
            library.config.disk = "disk-v1".into();
            library.config.tiny_placeholders = false;
            library
                .disk_provider(provider)
                .width_calculator(FixedWidths)
                .upload_visibility(WriteDuringResponsive {
                    armed: armed.clone(),
                    action,
                });
            let app = app_with_library(root.path(), library.clone(), php_table);
            support::migrate(&app).await;
            app.scope(async || {
                if php_table {
                    create_php_media_table().await?;
                }
                let media = library
                    .add_media_from_bytes(
                        &ModelRef::new("article", 1),
                        "photo.png",
                        support::image(),
                    )
                    .to_media_collection("photos", None)
                    .await?;
                armed.store(true, Ordering::SeqCst);
                let result = library.generate_responsive_images(media.id, "").await;
                match action {
                    "edit" => {
                        result?;
                        let media = library.find(media.id).await?;
                        assert_eq!(media.name, "Edited during responsive generation");
                        assert_eq!(media.order_column, 17);
                        assert!(library.responsive_images_exist(&media, "").await?);
                    }
                    "delete" => {
                        result?;
                        assert!(matches!(
                            library.find(media.id).await,
                            Err(Error::NotFound(_))
                        ));
                        assert_eq!(
                            library
                                .clean_unreferenced("disk-v1", "1", true)
                                .await?
                                .processed,
                            1
                        );
                    }
                    _ => {
                        assert!(matches!(result, Err(Error::Conflict(_))));
                        let media = library.find(media.id).await?;
                        assert_eq!(media.file_name, "renamed.png");
                        assert!(media.responsive_images.is_empty());
                        assert_eq!(
                            library
                                .clean_unreferenced("disk-v1", "1", true)
                                .await?
                                .processed,
                            0
                        );
                        library.generate_responsive_images(media.id, "").await?;
                        assert!(
                            library
                                .responsive_images_exist(&library.find(media.id).await?, "")
                                .await?
                        );
                    }
                }
                Ok::<_, laravel::Error>(())
            })
            .await?;
        }
    }
    Ok(())
}
