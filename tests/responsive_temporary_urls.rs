mod support;

use laravel::{Application, config::database::ConnectionConfig, config::filesystems::LocalDisk};
use laravel::{storage, testing::MakesHttpRequests, time::Timestamp};
use spatie_medialibrary::*;

struct Cdn;
impl UrlGenerator for Cdn {
    fn url(&self, disk: &str, path: &str, _version: Option<u64>) -> Result<String> {
        Ok(format!("https://cdn.test/{disk}/{path}"))
    }
}

struct SignedCdn;
impl UrlGenerator for SignedCdn {
    fn url(&self, disk: &str, path: &str, version: Option<u64>) -> Result<String> {
        Cdn.url(disk, path, version)
    }

    fn responsive_image_temporary_url(
        &self,
        disk: &str,
        path: &str,
        expires_at: u64,
        options: &[(&str, &str)],
    ) -> Option<Result<String>> {
        let mut url = url::Url::parse("https://signed.test/").unwrap();
        url.path_segments_mut().unwrap().extend([disk, path]);
        url.query_pairs_mut()
            .append_pair("expires", &expires_at.to_string())
            .extend_pairs(options.iter().copied());
        Some(Ok(url.into()))
    }
}

struct FailedSigner;
impl UrlGenerator for FailedSigner {
    fn url(&self, disk: &str, path: &str, version: Option<u64>) -> Result<String> {
        Cdn.url(disk, path, version)
    }

    fn responsive_image_temporary_url(
        &self,
        _disk: &str,
        _path: &str,
        _expires_at: u64,
        _options: &[(&str, &str)],
    ) -> Option<Result<String>> {
        Some(Err(Error::Invalid("signing service unavailable".into())))
    }
}

struct TwoWidths;
impl WidthCalculator for TwoWidths {
    fn widths(&self, _file_size: u64, width: u32, _height: u32) -> Vec<u32> {
        vec![width, width / 2]
    }
}

struct CustomPaths;
impl PathGenerator for CustomPaths {
    fn directory(&self, media: &Media) -> String {
        format!("custom/{}/tést files", media.id)
    }
}

fn configured_library() -> MediaLibrary {
    let mut library = MediaLibrary::new();
    library.config.responsive_images_scheduling = Scheduling::Immediate;
    library
        .width_calculator(TwoWidths)
        .path_generator(CustomPaths);
    library.register_conversion(
        "article",
        Conversion::new("thumb")
            .width(30)
            .with_responsive_images()
            .non_queued()
            .non_optimized(),
    );
    library
}

async fn media(library: &MediaLibrary, disk: &str) -> Result<Media> {
    let media = library
        .add_media_from_bytes(&ModelRef::new("article", 7), "photo.png", support::image())
        .with_responsive_images()
        .storing_conversions_on_disk(disk)
        .to_media_collection("photos", Some("public"))
        .await?;
    library.find(media.id).await
}

#[tokio::test]
async fn custom_responsive_signer_receives_saved_paths_expiry_and_options() -> laravel::Result<()> {
    let root = tempfile::tempdir()?;
    let app = support::application(root.path());
    support::migrate(&app).await;
    app.scope(async || {
        let mut library = configured_library();
        let mut media = media(&library, "conversions").await?;
        let public_srcset = library.srcset(&media, "").await?;
        let public_html = library.img(&media, "", &[]).await?;
        library.url_generator(SignedCdn);
        // Stored paths remain authoritative after changing the path generator.
        library.path_generator(DefaultPathGenerator::default());
        // Custom signers can work without a registered storage disk.
        media.conversions_disk = "custom-storage".into();
        for (conversion, widths) in [("", [96, 48]), ("thumb", [30, 15])] {
            let urls = library
                .get_responsive_image_temporary_urls(
                    &media,
                    conversion,
                    Some(1_900_000_000),
                    &[("ResponseContentType", "image/jpeg"), ("token", "a & b")],
                )
                .await?;
            assert_eq!(urls.len(), 2);
            for (url, image) in urls.iter().zip(&media.responsive_images[conversion]) {
                let mut expected = url::Url::parse("https://signed.test/")?;
                expected.path_segments_mut().unwrap().extend(["custom-storage", &image.path]);
                assert_eq!(
                    url,
                    &format!("{expected}?expires=1900000000&ResponseContentType=image%2Fjpeg&token=a+%26+b")
                );
                assert!(image.path.starts_with("custom/1/tést files/responsive-images/"));
            }
            assert_eq!(
                library.get_temporary_srcset(
                    &media, conversion, Some(1_900_000_000),
                    &[("ResponseContentType", "image/jpeg"), ("token", "a & b")],
                ).await?,
                format!(
                    "{} {}w, {} {}w",
                    urls[0], widths[0], urls[1], widths[1],
                )
            );
        }
        library.url_generator(Cdn);
        media.conversions_disk = "conversions".into();
        assert!(!library.srcset(&media, "").await?.contains("expires="));
        assert!(!library.img(&media, "", &[]).await?.contains("expires="));
        let plain = configured_library();
        assert_eq!(plain.srcset(&media, "").await?, public_srcset);
        assert_eq!(plain.img(&media, "", &[]).await?, public_html);
        library.url_generator(FailedSigner);
        for conversion in ["", "thumb"] {
            assert!(library.get_temporary_srcset(&media, conversion, Some(1_900_000_000), &[])
                .await.unwrap_err().to_string().contains("signing service unavailable"));
            assert!(library.get_responsive_image_temporary_urls(&media, conversion, Some(1_900_000_000), &[])
                .await.unwrap_err().to_string().contains("signing service unavailable"));
        }
        Ok(())
    }).await
}

#[tokio::test]
async fn disk_fallback_serves_private_images_and_rejects_invalid_signatures() -> laravel::Result<()>
{
    let root = tempfile::tempdir()?;
    let database = root.path().join("database.sqlite");
    let originals = root.path().join("originals");
    let derivatives = root.path().join("derivatives");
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
            config
                .filesystems
                .add_disk("public", LocalDisk::new(originals).mount("/originals"));
            config.filesystems.add_disk(
                "conversions",
                LocalDisk::new(derivatives).mount("/derivatives"),
            );
        })
        .create();
    support::migrate(&app).await;
    app.freeze_time();
    for custom in [false, true] {
        for disk in ["public", "conversions"] {
            let urls = app
                .scope(async || {
                    let mut library = configured_library();
                    if custom {
                        library.url_generator(Cdn);
                    }
                    let media = media(&library, disk).await?;
                    let expiry = laravel::now().timestamp().as_second() as u64 + 600;
                    let mut downloads = Vec::new();
                    for (conversion, widths) in [("", [96, 48]), ("thumb", [30, 15])] {
                        let urls = library
                            .get_responsive_image_temporary_urls(
                                &media,
                                conversion,
                                Some(expiry),
                                &[],
                            )
                            .await?;
                        assert_eq!(urls.len(), 2);
                        assert_eq!(
                            library
                                .get_temporary_srcset(&media, conversion, Some(expiry), &[])
                                .await?,
                            format!("{} {}w, {} {}w", urls[0], widths[0], urls[1], widths[1])
                        );
                        for (url, image) in
                            urls.into_iter().zip(&media.responsive_images[conversion])
                        {
                            let expected = storage::disk(disk)?
                                .temporary_url(&image.path, Timestamp::from_second(expiry as i64)?)
                                .await?;
                            assert_eq!(url, expected);
                            downloads
                                .push((url, storage::disk(disk)?.get(&image.path).await?.to_vec()));
                        }
                    }
                    Ok::<_, laravel::Error>(downloads)
                })
                .await?;
            for (url, bytes) in &urls {
                let response = app.get(url).await;
                response.assert_ok();
                assert_eq!(response.text(), String::from_utf8_lossy(bytes));
                app.get(url.split('?').next().unwrap())
                    .await
                    .assert_not_found();
                app.get(format!("{url}tampered")).await.assert_not_found();
            }
            let expiry = app
                .scope(async || laravel::now().timestamp().as_second() + 601)
                .await;
            app.travel_to(Timestamp::from_second(expiry)?);
            app.get(&urls[0].0).await.assert_not_found();
            app.travel_back().freeze_time();
        }
    }
    Ok(())
}

#[tokio::test]
async fn default_lifetime_empty_sets_and_signing_errors() -> laravel::Result<()> {
    let root = tempfile::tempdir()?;
    let app = support::application(root.path());
    support::migrate(&app).await;
    app.freeze_time();
    app.scope(async || {
        let mut library = configured_library();
        assert_eq!(library.config.temporary_url_default_lifetime, 5);
        let media = media(&library, "conversions").await?;
        for minutes in [5, 17] {
            library.config.temporary_url_default_lifetime = minutes;
            let expiry = laravel::now().timestamp().as_second() as u64 + minutes * 60;
            for conversion in ["", "thumb"] {
                assert_eq!(
                    library
                        .get_responsive_image_temporary_urls(&media, conversion, None, &[])
                        .await?,
                    library
                        .get_responsive_image_temporary_urls(&media, conversion, Some(expiry), &[])
                        .await?
                );
                assert_eq!(
                    library
                        .get_temporary_srcset(&media, conversion, None, &[])
                        .await?,
                    library
                        .get_temporary_srcset(&media, conversion, Some(expiry), &[])
                        .await?
                );
            }
        }
        assert!(
            library
                .get_responsive_image_temporary_urls(&media, "missing", None, &[])
                .await?
                .is_empty()
        );
        assert_eq!(
            library
                .get_temporary_srcset(&media, "missing", None, &[])
                .await?,
            ""
        );
        assert!(
            library
                .get_temporary_srcset(&media, "", Some(u64::MAX), &[])
                .await
                .is_err()
        );
        library.config.temporary_url_default_lifetime = u64::MAX;
        assert!(
            library
                .get_temporary_srcset(&media, "", None, &[])
                .await
                .is_err()
        );
        assert!(
            library
                .get_temporary_srcset(
                    &media,
                    "",
                    Some(1_900_000_000),
                    &[("ResponseContentType", "image/jpeg")]
                )
                .await
                .unwrap_err()
                .to_string()
                .contains("options require")
        );
        Ok(())
    })
    .await
}
