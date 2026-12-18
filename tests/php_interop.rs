#![recursion_limit = "256"]

mod support;

use laravel::{
    Application,
    config::{database::ConnectionConfig, filesystems::LocalDisk},
    container::Inject,
    db,
    event::Event,
    foundation::ApplicationBuilder,
    model::{Column, Draft, Hooks, model},
    time::Timestamp,
};
use serde_json::{Value, json};
use spatie_medialibrary::*;
use std::{path::Path, process::Command};

#[model(table = "custom_media", hooks)]
pub struct CustomPhpMedia {
    pub id: i64,
    pub model_type: String,
    pub model_id: i64,
    pub uuid: Option<String>,
    pub collection_name: String,
    pub name: String,
    pub file_name: String,
    pub mime_type: Option<String>,
    pub disk: String,
    pub conversions_disk: Option<String>,
    pub size: i64,
    pub manipulations: Value,
    pub custom_properties: Value,
    pub generated_conversions: Value,
    pub responsive_images: Value,
    pub order_column: Option<i64>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
    pub credit: String,
}

impl Hooks for CustomPhpMedia {
    async fn creating(draft: &mut Draft<Self>) -> laravel::Result<()> {
        draft.set(Self::credit, "Custom PHP model hook".to_owned());
        draft.set(Self::file_name, "hook.png".to_owned());
        Ok(())
    }
}

impl PhpMediaModel for CustomPhpMedia {
    type OwnerKey = i64;
    fn owner_key(key: &ModelKey) -> Result<i64> {
        match key {
            ModelKey::Integer(key) => Ok(*key),
            _ => Err(Error::Invalid("integer owner required".into())),
        }
    }
    fn media_query() -> db::Builder<Self> {
        Self::query()
    }
    const MODEL_TYPE: Column<Self, String> = Self::model_type;
    const MODEL_ID: Column<Self, i64> = Self::model_id;
    const UUID: Column<Self, Option<String>> = Self::uuid;
    const COLLECTION: Column<Self, String> = Self::collection_name;
    const NAME: Column<Self, String> = Self::name;
    const FILE_NAME: Column<Self, String> = Self::file_name;
    const MIME_TYPE: Column<Self, Option<String>> = Self::mime_type;
    const DISK: Column<Self, String> = Self::disk;
    const CONVERSIONS_DISK: Column<Self, Option<String>> = Self::conversions_disk;
    const SIZE: Column<Self, i64> = Self::size;
    const MANIPULATIONS: Column<Self, Value> = Self::manipulations;
    const CUSTOM_PROPERTIES: Column<Self, Value> = Self::custom_properties;
    const GENERATED_CONVERSIONS: Column<Self, Value> = Self::generated_conversions;
    const RESPONSIVE_IMAGES: Column<Self, Value> = Self::responsive_images;
    const ORDER: Column<Self, Option<i64>> = Self::order_column;
    const CREATED_AT: Column<Self, Option<Timestamp>> = Self::created_at;
    const UPDATED_AT: Column<Self, Option<Timestamp>> = Self::updated_at;
}

fn php(operation: &str, root: &Path) {
    let output = Command::new("php")
        .arg("tests/php/roundtrip.php")
        .arg(operation)
        .arg(root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    print!("{}", String::from_utf8_lossy(&output.stdout));
}

fn copy_fixture(source: &Path, destination: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(destination)?;
    for entry in std::fs::read_dir(source)? {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            copy_fixture(&entry.path(), &destination.join(entry.file_name()))?;
        } else {
            std::fs::copy(entry.path(), destination.join(entry.file_name()))?;
        }
    }
    Ok(())
}

fn app(root: &Path, library: MediaLibrary) -> Application {
    configure(root, library).create()
}

fn configure(root: &Path, library: MediaLibrary) -> ApplicationBuilder {
    let root = root.to_owned();
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(service_provider().without_migrations());
        })
        .with_config(move |config, _| {
            config.database.add_connection(
                "sqlite",
                ConnectionConfig::new(format!(
                    "sqlite://{}?mode=rwc",
                    root.join("database.sqlite").display()
                )),
            );
            config.database.default = "sqlite".into();
            config.filesystems.add_disk(
                "public",
                LocalDisk::new(root.join("originals"))
                    .mount("/media")
                    .public(),
            );
            config.filesystems.add_disk(
                "conversions",
                LocalDisk::new(root.join("derivatives"))
                    .mount("/derivatives")
                    .public(),
            );
        })
        .with_services(move |services| {
            services.instance(library);
        })
}

fn encoded(format: image::ImageFormat) -> Vec<u8> {
    let mut bytes = std::io::Cursor::new(Vec::new());
    image::load_from_memory(&support::image())
        .unwrap()
        .write_to(&mut bytes, format)
        .unwrap();
    bytes.into_inner()
}

fn library() -> MediaLibrary {
    let mut library = MediaLibrary::new();
    library.use_php_media_model::<PhpMediaRecord>().unwrap();
    library.config.conversions_disk = Some("conversions".into());
    library.config.responsive_images_scheduling = Scheduling::Immediate;
    library.config.tiny_placeholders = false;
    library.register_conversion(
        "article",
        Conversion::new("thumb")
            .width(24)
            .format(OutputFormat::Png)
            .non_queued()
            .non_optimized(),
    );
    library.register_conversion(
        "article",
        Conversion::new("stored")
            .width(30)
            .format(OutputFormat::Png)
            .non_queued()
            .non_optimized(),
    );
    library.register_conversion(
        "article",
        Conversion::new("kept")
            .width(8)
            .keep_original_image_format()
            .perform_on_collections(["kept"])
            .non_queued()
            .non_optimized(),
    );
    library
}

#[laravel::test]
async fn php_v11_rows_and_files_can_be_read_updated_and_written_by_rust() -> laravel::Result<()> {
    let root = tempfile::tempdir()?;
    copy_fixture(Path::new("tests/fixtures/php-media"), root.path())?;
    let library = library();
    let app = app(root.path(), library.clone());
    support::migrate(&app).await;
    app.scope(async || {
        let expected: Value =
            serde_json::from_slice(&std::fs::read(root.path().join("expected.json"))?)?;
        let owner = ModelRef::new("article", 7_i64);
        let mut media = library.get_first_media(&owner, "photos").await?.unwrap();
        assert_eq!(media.original_path, expected["original"]);
        assert_eq!(library.get_path(&media, "thumb")?.1, expected["conversion"]);
        assert!(!media.has_generated_conversion("pending"));
        assert_eq!(
            media.get_custom_property("flags"),
            Some(&json!([true, false]))
        );
        assert_eq!(
            media.get_custom_property("caption.en"),
            Some(&json!("Written by PHP"))
        );
        assert_eq!(
            library.download(&media, "").await?.bytes,
            std::fs::read(root.path().join("originals/1/source.png"))?
        );
        assert_eq!(
            image::load_from_memory(&library.download(&media, "thumb").await?.bytes)?.width(),
            24
        );
        assert!(
            library
                .get_url(&media, "thumb")
                .await?
                .ends_with("/derivatives/1/conversions/source-thumb.png")
        );
        assert!(
            library
                .srcset(&media, "")
                .await?
                .contains("source___media_library_original_96_32.png 96w")
        );
        assert!(library.responsive_images_exist(&media, "").await?);
        assert!(
            library
                .img(&media, "", &[])
                .await?
                .contains("data:image/svg+xml;base64,")
        );
        library.regenerate(media.id, &["stored"], false).await?;
        let stored = image::load_from_memory(
            &library
                .download(&library.find(media.id).await?, "stored")
                .await?
                .bytes,
        )?
        .to_rgb8();
        assert_eq!(stored.width(), 12);
        assert!(
            stored
                .pixels()
                .all(|pixel| pixel[0] == pixel[1] && pixel[1] == pixel[2])
        );
        media.set_custom_property("caption.en", json!("Updated by Rust"))?;
        library.save(&mut media).await?;
        let row = PhpMediaRecord::find(media.id).await?.unwrap();
        assert_eq!(row.model_id, 7);
        assert_eq!(row.generated_conversions["thumb"], json!(true));
        assert_eq!(row.generated_conversions["pending"], json!(false));
        assert_eq!(
            row.manipulations["pending"]["customOperation"],
            json!(["untouched"])
        );
        assert_eq!(row.custom_properties["rating"], json!(4.5));
        assert!(
            row.responsive_images["media_library_original"]["base64svg"]
                .as_str()
                .unwrap()
                .starts_with("data:image/svg+xml;base64,")
        );
        let written = library
            .add_media_from_bytes(&owner, "rust.png", support::image())
            .with_custom_properties(json!({"caption": {"en": "Written by Rust"}}))
            .with_responsive_images()
            .to_media_collection("rust", None)
            .await?;
        assert_eq!(written.original_path, format!("{}/rust.png", written.id));
        assert_eq!(
            library.download(&written, "").await?.bytes,
            support::image()
        );
        assert_eq!(
            library.download(&written, "thumb").await?.content_type,
            "image/png"
        );
        library.regenerate(written.id, &[], false).await?;
        assert!(
            library
                .conversion_exists(&library.find(written.id).await?, "thumb")
                .await?
        );
        library.generate_responsive_images(written.id, "").await?;
        assert!(
            library
                .responsive_images_exist(&library.find(written.id).await?, "")
                .await?
        );
        Ok::<_, laravel::Error>(())
    })
    .await?;
    Ok(())
}

#[laravel::test]
#[ignore = "requires composer install --working-dir=tests/php; executed in Linux CI"]
async fn running_php_and_rust_share_the_same_database_and_files_in_both_directions()
-> laravel::Result<()> {
    php_roundtrip(false).await
}

#[laravel::test]
#[ignore = "requires composer install --working-dir=tests/php; executed in Linux CI"]
async fn running_php_and_rust_share_provider_disks_and_prefixed_files() -> laravel::Result<()> {
    php_roundtrip(true).await
}

async fn php_roundtrip(use_provider: bool) -> laravel::Result<()> {
    let root = tempfile::tempdir()?;
    php("generate", root.path());
    let mut library = library();
    if use_provider {
        struct PhpDisks(std::path::PathBuf);
        impl DiskProvider for PhpDisks {
            fn resolve<'a>(
                &'a self,
                name: &'a str,
            ) -> futures_util::future::BoxFuture<'a, Result<ResolvedDisk>> {
                Box::pin(async move {
                    let prefix = match name {
                        "public" => "originals",
                        "conversions" => "derivatives",
                        _ => return Err(Error::Invalid(format!("unknown disk: {name}"))),
                    };
                    Ok(ResolvedDisk::with_prefix(
                        laravel::storage::build(LocalDisk::new(&self.0).mount("/shared").public())?,
                        prefix,
                    ))
                })
            }
        }
        struct PhpDiskUrls;
        impl UrlGenerator for PhpDiskUrls {
            fn url(&self, disk: &str, path: &str, _version: Option<u64>) -> Result<String> {
                let (prefix, mount) = match disk {
                    "public" => ("originals/", "/media"),
                    "conversions" => ("derivatives/", "/derivatives"),
                    _ => return Err(Error::Invalid(format!("unknown disk: {disk}"))),
                };
                let path = path
                    .strip_prefix(prefix)
                    .ok_or_else(|| Error::Invalid("missing provider prefix".into()))?;
                Ok(format!("{mount}/{path}"))
            }
        }
        library
            .disk_provider(PhpDisks(root.path().to_owned()))
            .url_generator(PhpDiskUrls);
    }
    library.config.tiny_placeholders = true;
    let app = app(root.path(), library.clone());
    support::migrate(&app).await;
    let id = app
        .scope(async || {
            let owner = ModelRef::new("article", 7_i64);
            let mut media = library.get_first_media(&owner, "photos").await?.unwrap();
            assert!(library.responsive_images_exist(&media, "").await?);
            assert_eq!(
                image::load_from_memory(&library.download(&media, "thumb").await?.bytes)?.width(),
                24
            );
            media.set_custom_property("caption.en", json!("Updated by Rust"))?;
            library.save(&mut media).await?;
            let rust = library
                .add_media_from_stream(&owner, "rust.png", std::io::Cursor::new(support::image()))?
                .with_custom_properties(json!({"caption": {"en": "Written by Rust"}}))
                .with_manipulations(
                    "stored",
                    vec![Manipulation::Width(11), Manipulation::Grayscale],
                )
                .with_responsive_images()
                .to_media_collection("rust", None)
                .await?;
            for (file_name, format) in [
                ("photo.jpeg", image::ImageFormat::Jpeg),
                ("scan.bmp", image::ImageFormat::Bmp),
            ] {
                library
                    .add_media_from_bytes(&owner, file_name, encoded(format))
                    .to_media_collection("kept", None)
                    .await?;
            }
            library
                .add_media_from_bytes(&owner, "rust-10:30.png", support::image())
                .to_media_collection("colons", None)
                .await?;
            library
                .add_media_from_bytes(&owner, "plain.txt", b"plain".to_vec())
                .to_media_collection("plain", None)
                .await?;
            let renamed = library.rename_media(rust.id, "renamed.png").await?;
            assert!(library.conversion_exists(&renamed, "thumb").await?);
            std::fs::write(
                root.path().join("image.html"),
                library.img(&renamed, "", &[]).await?,
            )?;
            assert!(
                !root
                    .path()
                    .join(format!("originals/{}/rust.png", rust.id))
                    .exists()
            );
            assert!(
                !root
                    .path()
                    .join(format!(
                        "derivatives/{}/conversions/rust-thumb.png",
                        rust.id
                    ))
                    .exists()
            );
            Ok::<_, laravel::Error>(rust.id)
        })
        .await?;
    php("verify", root.path());
    app.scope(async || {
        let media = library.find(id).await?;
        assert_eq!(
            media.get_custom_property("php_roundtrip"),
            Some(&json!(true))
        );
        assert_eq!(media.file_name, "php-renamed.png");
        assert_eq!(library.download(&media, "").await?.bytes, support::image());
        assert!(library.conversion_exists(&media, "thumb").await?);
        let colon = library
            .get_first_media(&ModelRef::new("article", 7_i64), "php-colons")
            .await?
            .unwrap();
        assert_eq!(colon.file_name, "scan-10:30.png");
        assert!(!library.download(&colon, "").await?.bytes.is_empty());
        let colon = library.regenerate(colon.id, &["thumb"], false).await?;
        assert!(library.conversion_exists(&colon, "thumb").await?);
        let kept = library
            .get_media(&ModelRef::new("article", 7_i64), "kept")
            .await?
            .into_iter()
            .find(|media| media.file_name == "php.jpeg")
            .unwrap();
        assert!(
            library
                .get_path(&kept, "kept")?
                .1
                .ends_with("/php-kept.jpeg")
        );
        assert!(library.conversion_exists(&kept, "kept").await?);
        let plain = library
            .get_media(&ModelRef::new("article", 7_i64), "plain")
            .await?
            .into_iter()
            .find(|media| media.file_name == "php.txt")
            .unwrap();
        library
            .copy_to(plain.id, &ModelRef::new("article", 8_i64), "copied", None)
            .await?;
        let mut moved_plain = library
            .move_media(
                plain.id,
                &ModelRef::new("article", 8_i64),
                "moved-plain",
                None,
            )
            .await?;
        assert!(matches!(
            library.find(plain.id).await,
            Err(Error::NotFound(_))
        ));
        assert_eq!(library.download(&moved_plain, "").await?.bytes, b"php");
        moved_plain.set_custom_property("review.checked", json!(true))?;
        library.save(&mut moved_plain).await?;
        let moved = library
            .move_media(id, &ModelRef::new("article", 8_i64), "moved", None)
            .await?;
        assert_ne!(moved.uuid, media.uuid);
        assert!(matches!(library.find(id).await, Err(Error::NotFound(_))));
        assert!(
            !root
                .path()
                .join(format!("originals/{id}/php-renamed.png"))
                .exists()
        );
        Ok::<_, laravel::Error>(())
    })
    .await?;
    php("verify-move", root.path());
    Ok(())
}

#[cfg(not(windows))]
#[laravel::test]
async fn file_names_with_colons_are_stored_like_php() -> laravel::Result<()> {
    let root = tempfile::tempdir()?;
    copy_fixture(Path::new("tests/fixtures/php-media"), root.path())?;
    let library = library();
    let app = app(root.path(), library.clone());
    app.scope(async || {
        let owner = ModelRef::new("article", 7_i64);
        let media = library
            .add_media_from_bytes(&owner, "scan-10:30.png", support::image())
            .to_media_collection("colons", None)
            .await?;
        assert_eq!(media.original_path, format!("{}/scan-10:30.png", media.id));
        assert!(
            root.path()
                .join(format!(
                    "derivatives/{}/conversions/scan-10:30-thumb.png",
                    media.id
                ))
                .exists()
        );
        assert_eq!(library.download(&media, "").await?.bytes, support::image());
        library.delete_media(media.id).await?;
        assert!(
            !root
                .path()
                .join("originals")
                .join(&media.original_path)
                .exists()
        );
        assert!(
            !root
                .path()
                .join("derivatives")
                .join(&media.generated_conversions["thumb"])
                .exists()
        );
        Ok::<_, laravel::Error>(())
    })
    .await?;
    Ok(())
}

#[cfg(windows)]
#[laravel::test]
async fn file_names_with_colons_are_rejected_on_windows() -> laravel::Result<()> {
    let root = tempfile::tempdir()?;
    copy_fixture(Path::new("tests/fixtures/php-media"), root.path())?;
    let library = library();
    let app = app(root.path(), library.clone());
    app.scope(async || {
        let owner = ModelRef::new("article", 7_i64);
        for name in ["scan-10:30.png", "scan.png:stream"] {
            assert!(matches!(
                library
                    .add_media_from_bytes(&owner, name, support::image())
                    .to_media_collection("colons", None)
                    .await,
                Err(Error::Invalid(_))
            ));
        }
        assert!(library.get_media(&owner, "colons").await?.is_empty());
        Ok::<_, laravel::Error>(())
    })
    .await?;
    Ok(())
}

#[laravel::test]
async fn kept_image_formats_use_php_conversion_extensions_and_encodings() -> laravel::Result<()> {
    check_kept_formats(&[
        (
            "photo.jpeg",
            image::ImageFormat::Jpeg,
            "photo-kept.jpeg",
            "image/jpeg",
        ),
        (
            "photo.JPEG",
            image::ImageFormat::Jpeg,
            "photo-kept.JPEG",
            "image/jpeg",
        ),
        (
            "scan.bmp",
            image::ImageFormat::Bmp,
            "scan-kept.jpg",
            "image/jpeg",
        ),
        (
            "logo.png",
            image::ImageFormat::Png,
            "logo-kept.png",
            "image/png",
        ),
    ])
    .await
}

#[laravel::test]
#[ignore = "requires ImageMagick; executed in macOS CI"]
async fn kept_tiff_uses_php_conversion_extension_and_encoding() -> laravel::Result<()> {
    check_kept_formats(&[(
        "scan.tiff",
        image::ImageFormat::Tiff,
        "scan-kept.jpg",
        "image/jpeg",
    )])
    .await
}

async fn check_kept_formats(
    cases: &[(&str, image::ImageFormat, &str, &str)],
) -> laravel::Result<()> {
    let root = tempfile::tempdir()?;
    copy_fixture(Path::new("tests/fixtures/php-media"), root.path())?;
    let library = library();
    let app = app(root.path(), library.clone());
    app.scope(async || {
        let owner = ModelRef::new("article", 7_i64);
        for &(file_name, format, conversion, mime) in cases {
            let added = library
                .add_media_from_bytes(&owner, file_name, encoded(format))
                .to_media_collection("kept", None)
                .await?;
            let media = library.find(added.id).await?;
            assert_eq!(
                library.get_path(&media, "kept")?.1,
                format!("{}/conversions/{conversion}", media.id)
            );
            assert!(library.conversion_exists(&media, "kept").await?);
            let download = library.download(&media, "kept").await?;
            assert_eq!(
                image::guess_format(&download.bytes)?.to_mime_type(),
                mime,
                "{file_name}"
            );
        }
        Ok::<_, laravel::Error>(())
    })
    .await?;
    Ok(())
}

#[laravel::test]
async fn media_for_many_php_owners_loads_in_one_query() -> laravel::Result<()> {
    let root = tempfile::tempdir()?;
    copy_fixture(Path::new("tests/fixtures/php-media"), root.path())?;
    let library = library();
    let app = app(root.path(), library.clone());
    app.scope(async || {
        let shared = ModelRef::new("article", 7_i64);
        let other = ModelRef::new("article", 8_i64);
        let added = library
            .add_media_from_bytes(&other, "rust.png", support::image())
            .to_media_collection("photos", None)
            .await?;
        let queries = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let counter = queries.clone();
        db::listen(move |query| {
            if query.sql.contains("media") {
                counter.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            }
        });
        let photos = library
            .get_media_for_owners(&[other, ModelRef::new("article", 9_i64), shared], "photos")
            .await?;
        assert_eq!(queries.load(std::sync::atomic::Ordering::SeqCst), 1);
        assert_eq!(
            photos[0].iter().map(|media| media.id).collect::<Vec<_>>(),
            [added.id]
        );
        assert!(photos[1].is_empty());
        assert_eq!(photos[2].len(), 1);
        assert_eq!(photos[2][0].original_path, "1/source.png");
        assert_eq!(
            library.get_path(&photos[2][0], "thumb")?.1,
            "1/conversions/source-thumb.png"
        );
        Ok::<_, laravel::Error>(())
    })
    .await?;
    Ok(())
}

#[laravel::test]
async fn rust_writes_empty_php_json_columns_as_arrays_like_php() -> laravel::Result<()> {
    let root = tempfile::tempdir()?;
    copy_fixture(Path::new("tests/fixtures/php-media"), root.path())?;
    let library = library();
    let app = app(root.path(), library.clone());
    app.scope(async || {
        let owner = ModelRef::new("article", 7_i64);
        let mut media = library
            .add_media_from_bytes(&owner, "plain.txt", b"plain".to_vec())
            .to_media_collection("plain", None)
            .await?;
        let columns = async |id: i64| {
            db::query!("SELECT manipulations || custom_properties || generated_conversions || responsive_images FROM media WHERE id = {id}")
                .scalar::<String>()
                .await
        };
        assert_eq!(columns(media.id).await?.as_deref(), Some("[][][][]"));
        media.name = "renamed".into();
        library.save(&mut media).await?;
        assert_eq!(columns(media.id).await?.as_deref(), Some("[][][][]"));
        Ok::<_, laravel::Error>(())
    })
    .await?;
    Ok(())
}

#[laravel::test]
async fn media_with_empty_php_json_columns_can_be_copied_like_php() -> laravel::Result<()> {
    let root = tempfile::tempdir()?;
    copy_fixture(Path::new("tests/fixtures/php-media"), root.path())?;
    let library = library();
    let app = app(root.path(), library.clone());
    app.scope(async || {
        let owner = ModelRef::new("article", 7_i64);
        let rust = library
            .add_media_from_bytes(&owner, "plain.txt", b"plain".to_vec())
            .to_media_collection("plain", None)
            .await?;
        db::query!("INSERT INTO media (model_type, model_id, uuid, collection_name, name, file_name, mime_type, disk, conversions_disk, size, manipulations, custom_properties, generated_conversions, responsive_images, order_column) VALUES ('article', 7, 'f0c7c1e2-5a8b-4d8e-9b1a-2f3c4d5e6f70', 'plain', 'php', 'plain.txt', 'text/plain', 'public', 'public', 5, '[]', '[]', '[]', '[]', 2)").statement().await?;
        let php = library.get_media(&owner, "plain").await?.pop().unwrap();
        assert_ne!(php.id, rust.id);
        std::fs::create_dir_all(root.path().join(format!("originals/{}", php.id)))?;
        std::fs::write(
            root.path().join(format!("originals/{}/plain.txt", php.id)),
            b"plain",
        )?;
        for id in [rust.id, php.id] {
            let copy = library
                .copy_to(id, &ModelRef::new("article", 8_i64), "copied", None)
                .await?;
            let mut media = library.find(id).await?;
            assert_eq!(media.custom_properties, json!({}));
            media.set_custom_property("checked", json!(true))?;
            let copy_id = copy.id;
            let columns = db::query!("SELECT manipulations || custom_properties || generated_conversions || responsive_images FROM media WHERE id = {copy_id}")
                .scalar::<String>()
                .await?;
            assert_eq!(columns.as_deref(), Some("[][][][]"));
        }
        Ok::<_, laravel::Error>(())
    })
    .await?;
    Ok(())
}

#[laravel::test]
async fn copies_php_conversions_with_legacy_disks_and_cleans_up_renamed_responsive_copies()
-> laravel::Result<()> {
    let root = tempfile::tempdir()?;
    copy_fixture(Path::new("tests/fixtures/php-media"), root.path())?;
    let mut library = library();
    library.config.conversions_disk = None;
    library.register_collection(
        "article",
        Collection::new("photos").with_responsive_images(),
    );
    let app = app(root.path(), library.clone());
    app.scope(async || {
        let owner = ModelRef::new("article", 7_i64);
        let source = library
            .add_media_from_bytes(&owner, "photo.png", support::image())
            .to_media_collection("photos", None)
            .await?;
        let path = source.generated_conversions["thumb"].clone();
        laravel::storage::disk("public")?
            .put(&path, b"prebuilt conversion".to_vec())
            .await?;
        let id = source.id;
        for legacy in [None, Some("")] {
            db::query!("UPDATE media SET conversions_disk = {legacy} WHERE id = {id}")
                .statement()
                .await?;
            let copy = library
                .copy_with_conversions(source.id, &owner, "photos", None, Some("renamed.png"))
                .await?;
            assert_eq!(copy.conversions_disk, "public");
            assert_eq!(
                library.download(&copy, "thumb").await?.bytes,
                b"prebuilt conversion"
            );
            assert!(copy.generated_conversions["thumb"].ends_with("/renamed-thumb.png"));
            assert!(
                copy.responsive_images[""]
                    .iter()
                    .all(|image| image.path.contains("renamed___media_library_original_"))
            );
            assert!(copy.responsive_images[""].iter().all(|image| {
                image
                    .path
                    .starts_with(&format!("{}/responsive-images/", copy.id))
            }));
            ExactFileRemover.remove(&copy).await?;
            assert!(
                laravel::storage::disk("public")?
                    .exists(&source.original_path)
                    .await?
            );
            assert!(library.responsive_images_exist(&source, "").await?);
            assert_eq!(
                laravel::storage::disk("public")?.get(&path).await?,
                b"prebuilt conversion".as_slice()
            );
        }
        Ok::<_, laravel::Error>(())
    })
    .await?;
    Ok(())
}

#[laravel::test]
async fn nullable_php_columns_and_uuid_owner_keys_work_without_a_revision_column()
-> laravel::Result<()> {
    let root = tempfile::tempdir()?;
    copy_fixture(Path::new("tests/fixtures/php-media"), root.path())?;
    let mut library = library();
    library.use_php_media_model::<PhpStringMediaRecord>()?;
    let app = app(root.path(), library.clone());
    app.scope(async || {
        db::query!("DELETE FROM media").statement().await?;
        db::query!("INSERT INTO media (model_type, model_id, collection_name, name, file_name, disk, size, manipulations, custom_properties, generated_conversions, responsive_images) VALUES ('article', 'a1b2-uuid', 'legacy', 'legacy', 'legacy.txt', 'public', 4, '[]', '[]', '[]', '[]')").statement().await?;
        let owner = ModelRef::new("article", "a1b2-uuid");
        let mut media = library.get_first_media(&owner, "legacy").await?.unwrap();
        assert_eq!(media.conversions_disk, "public");
        assert!(media.uuid.is_nil());
        media.set_custom_property("legacy", json!(true))?;
        library.save(&mut media).await?;
        assert_eq!(PhpStringMediaRecord::find(media.id).await?.unwrap().custom_properties["legacy"], json!(true));
        let new = library.add_media_from_bytes(&owner, "text.txt", b"test".to_vec()).to_media_collection("files", None).await?;
        assert_eq!(PhpStringMediaRecord::find(new.id).await?.unwrap().model_id, "a1b2-uuid");
        Ok::<_, laravel::Error>(())
    }).await?;
    Ok(())
}

#[laravel::test]
async fn php_model_hooks_extra_columns_and_prefixed_paths_remain_overridable() -> laravel::Result<()>
{
    let root = tempfile::tempdir()?;
    copy_fixture(Path::new("tests/fixtures/php-media"), root.path())?;
    let mut library = library();
    library.use_php_media_model::<CustomPhpMedia>()?;
    library.path_generator(DefaultPathGenerator {
        prefix: "tenant/media".into(),
    });
    let app = app(root.path(), library.clone());
    app.scope(async || {
        db::query!("ALTER TABLE media RENAME TO custom_media")
            .statement()
            .await?;
        let owner = ModelRef::new("article", 7_i64);
        let mut media = library
            .add_media_from_bytes(&owner, "custom.png", support::image())
            .to_media_collection("custom", None)
            .await?;
        assert_eq!(
            media.original_path,
            format!("tenant/media/{}/hook.png", media.id)
        );
        assert!(
            root.path()
                .join("originals")
                .join(&media.original_path)
                .exists()
        );
        media.set_custom_property("custom", json!(true))?;
        library.save(&mut media).await?;
        assert_eq!(
            CustomPhpMedia::find(media.id).await?.unwrap().credit,
            "Custom PHP model hook"
        );
        assert_eq!(library.download(&media, "").await?.bytes, support::image());
        assert!(library.conversion_exists(&media, "thumb").await?);
        Ok::<_, laravel::Error>(())
    })
    .await?;
    Ok(())
}

/// An application in which someone writes the media while its `thumb` conversion runs, after the
/// conversion read the row, as another worker or request would. The media's `during_thumb` custom
/// property says what they do.
fn app_with_a_write_during_the_thumb_conversion(root: &Path, library: MediaLibrary) -> Application {
    configure(root, library)
        .with_events(|events, _| {
            events.listen_at_dispatch(
                async |event: Event<ConversionWillStart>, library: Inject<MediaLibrary>| {
                    let media = &event.media;
                    if event.conversion.name != "thumb" {
                        return Ok(());
                    }
                    match media
                        .get_custom_property("during_thumb")
                        .and_then(Value::as_str)
                    {
                        Some("stored") => {
                            library.perform_conversion(media.id, &stored()).await?;
                        }
                        Some("reorder") => {
                            library.set_new_order(&media.owner, &[media.id], 7).await?;
                            let mut media = library.find(media.id).await?;
                            media.name = "Renamed by a reorder".into();
                            media.custom_properties = json!({"caption": "Kept"});
                            library.save(&mut media).await?;
                        }
                        Some("rename") if media.file_name == "source.png" => {
                            library.rename_media(media.id, "renamed.png").await?;
                        }
                        Some("manipulate")
                            if media.attributes["_php_manipulations"]
                                .get("thumb")
                                .is_none() =>
                        {
                            let id = media.id;
                            let manipulations = json!({"thumb": {"greyscale": []}}).to_string();
                            db::query!(
                                "UPDATE media SET manipulations = {manipulations} WHERE id = {id}"
                            )
                            .statement()
                            .await?;
                        }
                        Some("delete") => {
                            library.delete_media(media.id).await?;
                        }
                        _ => {}
                    }
                    Ok::<_, laravel::Error>(())
                },
            );
        })
        .create()
}

fn thumb() -> Conversion {
    Conversion::new("thumb")
        .width(24)
        .format(OutputFormat::Png)
        .non_queued()
        .non_optimized()
}

fn stored() -> Conversion {
    Conversion::new("stored")
        .width(30)
        .format(OutputFormat::Png)
        .non_queued()
        .non_optimized()
}

/// Run `thumb` on the PHP fixture's media, without any conversion yet, while someone does
/// `during_thumb`.
async fn convert_thumb_during(
    during_thumb: &str,
    root: &Path,
) -> laravel::Result<(MediaLibrary, Application)> {
    copy_fixture(Path::new("tests/fixtures/php-media"), root)?;
    std::fs::remove_dir_all(root.join("derivatives/1/conversions"))?;
    let library = library();
    let app = app_with_a_write_during_the_thumb_conversion(root, library.clone());
    support::migrate(&app).await;
    app.scope(async || {
        let properties = json!({"during_thumb": during_thumb}).to_string();
        db::query!("UPDATE media SET generated_conversions = '[]', custom_properties = {properties} WHERE id = 1")
            .statement()
        .await?;
        Ok::<_, laravel::Error>(())
    })
    .await?;
    Ok((library, app))
}

#[laravel::test]
async fn two_conversions_of_one_php_media_at_once_keep_both() -> laravel::Result<()> {
    let root = tempfile::tempdir()?;
    let (library, app) = convert_thumb_during("stored", root.path()).await?;
    app.scope(async || {
        library.perform_conversion(1, &thumb()).await?;
        let media = library.find(1).await?;
        assert!(
            media.has_generated_conversion("thumb"),
            "{:?}",
            media.generated_conversions
        );
        assert!(
            media.has_generated_conversion("stored"),
            "{:?}",
            media.generated_conversions
        );
        Ok::<_, laravel::Error>(())
    })
    .await?;
    Ok(())
}

#[laravel::test]
async fn a_php_media_reordered_and_edited_during_a_conversion_keeps_the_changes()
-> laravel::Result<()> {
    let root = tempfile::tempdir()?;
    let (library, app) = convert_thumb_during("reorder", root.path()).await?;
    app.scope(async || {
        library.perform_conversion(1, &thumb()).await?;
        let media = library.find(1).await?;
        assert_eq!(media.order_column, 7);
        assert_eq!(media.name, "Renamed by a reorder");
        assert_eq!(media.custom_properties, json!({"caption": "Kept"}));
        assert!(media.has_generated_conversion("thumb"));
        Ok::<_, laravel::Error>(())
    })
    .await?;
    Ok(())
}

#[laravel::test]
async fn a_php_media_renamed_during_a_conversion_is_converted_again_on_retry() -> laravel::Result<()>
{
    let root = tempfile::tempdir()?;
    let (library, app) = convert_thumb_during("rename", root.path()).await?;
    app.scope(async || {
        let stale = library.perform_conversion(1, &thumb()).await;
        assert!(matches!(stale, Err(Error::Conflict(1))), "{stale:?}");
        let media = library.find(1).await?;
        assert_eq!(media.file_name, "renamed.png");
        assert!(!media.has_generated_conversion("thumb"));
        assert!(
            !root
                .path()
                .join("derivatives/1/conversions/source-thumb.png")
                .exists()
        );

        library.perform_conversion(1, &thumb()).await?;
        let media = library.find(1).await?;
        assert!(media.has_generated_conversion("thumb"));
        assert!(
            root.path()
                .join("derivatives/1/conversions/renamed-thumb.png")
                .exists()
        );
        Ok::<_, laravel::Error>(())
    })
    .await?;
    Ok(())
}

#[laravel::test]
async fn a_conversion_of_a_php_media_given_new_manipulations_meanwhile_is_converted_again()
-> laravel::Result<()> {
    let root = tempfile::tempdir()?;
    let (library, app) = convert_thumb_during("manipulate", root.path()).await?;
    app.scope(async || {
        let stale = library.perform_conversion(1, &thumb()).await;
        assert!(matches!(stale, Err(Error::Conflict(1))), "{stale:?}");
        assert!(!library.find(1).await?.has_generated_conversion("thumb"));

        library.perform_conversion(1, &thumb()).await?;
        assert!(library.find(1).await?.has_generated_conversion("thumb"));
        Ok::<_, laravel::Error>(())
    })
    .await?;
    Ok(())
}

#[laravel::test]
async fn a_conversion_of_a_php_media_deleted_meanwhile_leaves_no_file() -> laravel::Result<()> {
    let root = tempfile::tempdir()?;
    let (library, app) = convert_thumb_during("delete", root.path()).await?;
    app.scope(async || {
        library.perform_conversion(1, &thumb()).await?;
        assert!(matches!(library.find(1).await, Err(Error::NotFound(1))));
        assert!(
            !root
                .path()
                .join("derivatives/1/conversions/source-thumb.png")
                .exists()
        );
        Ok::<_, laravel::Error>(())
    })
    .await?;
    Ok(())
}
