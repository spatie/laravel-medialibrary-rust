use super::{TemporaryUploadModel, TemporaryUploads};
use crate::Error;
use laravel::{
    container::Inject,
    http::{Json, Request, UploadedFile},
    routing::Router,
};
use serde::Deserialize;

pub const COMPONENT_SCRIPT: &str = include_str!("../../resources/uploads.js");
pub const COMPONENT_STYLES: &str = include_str!("../../resources/uploads.css");

#[derive(Deserialize, laravel::validation::Validate)]
#[validate(anyone)]
struct UploadRequest {
    #[validate(required)]
    file: UploadedFile,
    #[serde(default)]
    name: String,
}

#[derive(Deserialize)]
struct DiscardRequest {
    uuid: uuid::Uuid,
}

/// Register inside the application's web group, behind its authentication and rate limiter.
/// Native web middleware supplies sessions, encrypted cookies and CSRF validation.
/// Applications may instead route the exported service through their own controllers.
pub fn routes<M: TemporaryUploadModel>(router: &mut Router) {
    router.post("/media-library/uploads", upload::<M>);
    router.post("/media-library/uploads/discard", discard::<M>);
}

/// Accept a temporary upload through an authenticated, session-enabled web route.
pub async fn upload<M: TemporaryUploadModel>(
    uploads: Inject<TemporaryUploads<M>>,
    request: Request,
) -> laravel::Result<Json<serde_json::Value>> {
    let form: UploadRequest = request.validate().await?;
    let media = uploads
        .create(
            &request.session()?.id(),
            form.file.client_name(),
            std::fs::File::open(form.file.path())?,
            &form.name,
        )
        .await
        .map_err(http_error)?;
    let media = uploads.library.find(media.id).await?;
    let preview_url = if media.has_generated_conversion("preview") {
        uploads.library.get_url(&media, "preview").await?
    } else {
        String::new()
    };
    Ok(Json(serde_json::json!({
        "uuid": media.uuid, "name": media.name, "size": media.size,
        "mime_type": media.mime_type, "extension": media.file_name.rsplit('.').next(),
        "preview_url": preview_url, "custom_properties": media.custom_properties
    })))
}

/// Discard a temporary upload belonging to the current session.
pub async fn discard<M: TemporaryUploadModel>(
    uploads: Inject<TemporaryUploads<M>>,
    request: Request,
) -> laravel::Result<Json<serde_json::Value>> {
    let form: DiscardRequest = request.parse()?;
    uploads
        .discard(&request.session()?.id(), form.uuid)
        .await
        .map_err(http_error)?;
    Ok(Json(serde_json::json!({"removed": true})))
}

fn http_error(error: Error) -> laravel::Error {
    match error {
        Error::Rejected(_) | Error::Invalid(_) | Error::TooBig { .. } => {
            laravel::abort_with(422, error.to_string())
        }
        _ => error.into(),
    }
}
