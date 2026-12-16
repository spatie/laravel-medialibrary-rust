#![cfg(feature = "s3")]
mod support;

use laravel::{
    Application,
    config::{database::ConnectionConfig, filesystems::S3Disk},
    storage,
};
use spatie_medialibrary::{
    aws_sdk_s3::{
        Client,
        config::{BehaviorVersion, Credentials, Region},
    },
    *,
};

#[laravel::test]
#[ignore = "requires MEDIA_S3_ENDPOINT pointing to an ACL-enabled S3 test server; executed in Linux CI"]
async fn public_acl_uploads_are_anonymously_readable_and_unselected_disks_stay_private()
-> laravel::Result<()> {
    let endpoint = std::env::var("MEDIA_S3_ENDPOINT")?;
    let root = tempfile::tempdir()?;
    let bucket = format!("media-{}", uuid::Uuid::new_v4());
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
    let mut library = MediaLibrary::new();
    library.upload_visibility(S3PublicVisibility::new().disk("public-s3", client.clone(), &bucket));
    library.config.responsive_images_scheduling = Scheduling::Immediate;
    library.config.tiny_placeholders = false;
    library.register_conversion(
        "article",
        Conversion::new("thumb")
            .width(24)
            .non_queued()
            .non_optimized(),
    );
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
            config.filesystems.add_disk("public-s3", disk.clone());
            config.filesystems.add_disk("private-s3", disk);
        })
        .with_services({
            let library = library.clone();
            move |services| {
                services.instance(library);
            }
        })
        .create();
    support::migrate(&app).await;
    let paths = app
        .scope(async || {
            let owner = ModelRef::new("article", 7_i64);
            let private = library
                .add_media_from_bytes(&owner, "private.txt", b"private".to_vec())
                .to_media_collection("private", Some("private-s3"))
                .await?;
            let media = library
                .add_media_from_stream(
                    &owner,
                    "public.png",
                    std::io::Cursor::new(support::image()),
                )?
                .with_responsive_images()
                .to_media_collection("photos", Some("public-s3"))
                .await?;
            let media = library.find(media.id).await?;
            let mut paths = vec![media.original_path.clone()];
            paths.extend(media.generated_conversions.values().cloned());
            paths.extend(
                media
                    .responsive_images
                    .values()
                    .flatten()
                    .map(|image| image.path.clone()),
            );
            assert_eq!(paths.len(), 3);
            let http = reqwest::Client::new();
            assert_eq!(
                http.get(library.get_url(&private, "").await?)
                    .send()
                    .await?
                    .status(),
                403
            );
            for path in &paths {
                let response = http
                    .get(storage::disk("public-s3")?.url(path).await?)
                    .send()
                    .await?;
                assert_eq!(response.status(), 200, "{path}");
                assert!(!response.bytes().await?.is_empty());
            }

            let responsive = library
                .add_media_from_bytes(&owner, "private.png", support::image())
                .with_responsive_images()
                .to_media_collection("private", Some("private-s3"))
                .await?;
            library
                .generate_responsive_images(responsive.id, "thumb")
                .await?;
            let responsive = library.find(responsive.id).await?;
            for conversion in ["", "thumb"] {
                let urls = library
                    .get_responsive_image_temporary_urls(&responsive, conversion, None, &[])
                    .await?;
                assert!(!urls.is_empty());
                assert_eq!(urls.len(), responsive.responsive_images[conversion].len());
                for (url, image) in urls.iter().zip(&responsive.responsive_images[conversion]) {
                    let disk = storage::disk("private-s3")?;
                    assert_eq!(
                        http.get(disk.url(&image.path).await?)
                            .send()
                            .await?
                            .status(),
                        403
                    );
                    let response = http.get(url).send().await?;
                    assert_eq!(response.status(), 200);
                    assert_eq!(response.bytes().await?, disk.get(&image.path).await?);
                    paths.push(image.path.clone());
                }
            }
            paths.push(responsive.original_path);
            paths.extend(responsive.generated_conversions.into_values());

            let renamed = library.rename_media(media.id, "renamed.png").await?;
            assert_eq!(
                http.get(library.get_url(&renamed, "").await?)
                    .send()
                    .await?
                    .status(),
                200
            );
            let mut denied = library.clone();
            denied.upload_visibility(S3PublicVisibility::new().disk(
                "public-s3",
                client.clone(),
                format!("missing-{bucket}"),
            ));
            assert!(
                denied
                    .add_media_from_bytes(&owner, "denied.txt", b"denied".to_vec())
                    .to_media_collection("denied", Some("public-s3"))
                    .await
                    .is_err()
            );
            assert!(!library.has_media(&owner, "denied").await?);
            let objects = client.list_objects_v2().bucket(&bucket).send().await?;
            assert!(
                objects
                    .contents()
                    .iter()
                    .all(|object| !object.key().unwrap().ends_with("denied.txt"))
            );
            paths.push(renamed.original_path);
            paths.push(private.original_path);
            Ok::<_, laravel::Error>(paths)
        })
        .await?;
    for path in paths {
        client
            .delete_object()
            .bucket(&bucket)
            .key(path)
            .send()
            .await?;
    }
    client.delete_bucket().bucket(&bucket).send().await?;
    Ok(())
}
