//! Local-only upload playground. Run `cargo run --example uploads -- migrate --force`,
//! then `cargo run --example uploads -- serve --host=0.0.0.0 --port=8000`.
use laravel::{
    Application,
    config::{database::ConnectionConfig, filesystems::LocalDisk},
    container::Inject,
    http::{Json, Request, Response},
};
use spatie_medialibrary::{
    MediaLibrary, ModelRef,
    uploads::{self, MediaRequestItem, TemporaryUpload, TemporaryUploads, UploadRules},
};

fn main() -> std::process::ExitCode {
    let root = std::env::var("MEDIA_PREVIEW_DIR")
        .unwrap_or_else(|_| ".amp/in/orb-backup/uploads-preview".into());
    if let Err(error) = std::fs::create_dir_all(&root) {
        eprintln!("{error}");
        return std::process::ExitCode::FAILURE;
    }
    let root = std::path::PathBuf::from(root);
    Application::configure()
        .with_providers(|providers| {
            providers.add(spatie_medialibrary::service_provider());
        })
        .with_config(move |config, _| {
            // This example is local-only. Real applications use their own APP_KEY and auth.
            config.app.key = Some("d".repeat(32));
            config.app.debug = true;
            config.database.default = "preview".into();
            let mut db = ConnectionConfig::new(format!(
                "sqlite://{}?mode=rwc",
                root.join("database.sqlite").display()
            ));
            db.max_connections = 1;
            config.database.add_connection("preview", db);
            config.filesystems.add_disk(
                "public",
                LocalDisk::new(root.join("media")).mount("/media").public(),
            );
            config.queue.default = "sync".into();
        })
        .with_services(|services| {
            let mut library = MediaLibrary::new();
            library.config.queue_conversions_by_default = false;
            let mut uploads = TemporaryUploads::<TemporaryUpload>::new(library.clone())
                .expect("default model uses the default connection");
            uploads.preview = uploads.preview.map(|preview| preview.non_optimized());
            services.instance(library);
            services.instance(uploads);
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                uploads::routes::<TemporaryUpload>(route);
                route.get("/", page);
                route.post("/save", save);
            });
        })
        .create()
        .run()
}

async fn page(uploads: Inject<TemporaryUploads>, request: Request) -> laravel::Result<Response> {
    let owner = ModelRef::new("UploadPlayground", request.session()?.id());
    let mut initial = serde_json::Map::new();
    for collection in ["photos", "attachment"] {
        let mut items = Vec::new();
        for item in uploads.library.get_media(&owner, collection).await? {
            let preview = if item.has_generated_conversion("preview") {
                uploads.library.get_url(&item, "preview").await?
            } else if item.mime_type.starts_with("image/") {
                uploads.library.get_url(&item, "").await?
            } else {
                String::new()
            };
            items.push(serde_json::json!({"uuid": item.uuid, "name": item.name, "size": item.size, "custom_properties": item.custom_properties, "preview_url": preview}));
        }
        initial.insert(collection.into(), items.into());
    }
    let json = serde_json::to_string(&initial)?.replace('<', "\\u003c");
    Ok(Response::new(
        include_str!("uploads.html")
            .replace("COMPONENT_STYLES", uploads::COMPONENT_STYLES)
            .replace("CSRF_TOKEN", &laravel::session::csrf_token()?)
            .replace("COMPONENT_SCRIPT", uploads::COMPONENT_SCRIPT)
            .replace("INITIAL_ITEMS", &json),
    )
    .with_header("Content-Type", "text/html; charset=utf-8"))
}

#[laravel::input]
struct SaveRequest {
    media: String,
    attachment: String,
}

async fn save(
    uploads: Inject<TemporaryUploads>,
    request: Request,
) -> laravel::Result<Json<serde_json::Value>> {
    let form: SaveRequest = request.parse()?;
    let items: Vec<MediaRequestItem> = serde_json::from_str(&form.media)?;
    let attachment: Vec<MediaRequestItem> = serde_json::from_str(&form.attachment)?;
    let session = request.session()?.id();
    let owner = ModelRef::new("UploadPlayground", session.clone());
    let saved = laravel::db::transaction(async |_| {
        let mut saved = 0;
        for (collection, items, maximum) in [("photos", items, 100), ("attachment", attachment, 1)]
        {
            saved += uploads
                .attach(
                    &session,
                    &owner,
                    collection,
                    &items,
                    true,
                    &UploadRules {
                        items: 0..=maximum,
                        ..UploadRules::default()
                    },
                )
                .await?
                .len();
        }
        Ok(saved)
    })
    .await?;
    Ok(Json(serde_json::json!({"saved": saved})))
}
