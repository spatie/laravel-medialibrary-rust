/// A fallible media operation.
pub type Result<T> = std::result::Result<T, Error>;

/// Media failures, including errors returned by the application's framework services.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("framework: {0}")]
    Framework(#[source] Box<dyn std::error::Error + Send + Sync>),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Image(#[from] image::ImageError),
    #[error(transparent)]
    ImageProcessing(#[from] spatie_image::Error),
    #[error(transparent)]
    Base64(#[from] base64::DecodeError),
    #[error(transparent)]
    Zip(#[from] zip::result::ZipError),
    #[error(transparent)]
    Optimization(#[from] spatie_image_optimizer::Error),
    #[error("invalid media input: {0}")]
    Invalid(String),
    #[error("media {0} does not exist")]
    NotFound(i64),
    #[error("media {0} changed concurrently; reload before retrying")]
    Conflict(i64),
    #[error("file is {actual} bytes; maximum is {maximum}")]
    TooBig { actual: u64, maximum: u64 },
    #[error("collection rejected the file: {0}")]
    Rejected(String),
    #[error("conversion is not generated: {0}")]
    Conversion(String),
    #[error("download failed: {0}")]
    Download(String),
}

impl From<laravel::Error> for Error {
    fn from(error: laravel::Error) -> Self {
        // Native transactions share errors, so their owned payload cannot be extracted.
        match error.downcast_ref::<Self>() {
            Some(Self::Invalid(message)) => Self::Invalid(message.clone()),
            Some(Self::NotFound(id)) => Self::NotFound(*id),
            Some(Self::Conflict(id)) => Self::Conflict(*id),
            Some(Self::TooBig { actual, maximum }) => Self::TooBig {
                actual: *actual,
                maximum: *maximum,
            },
            Some(Self::Rejected(message)) => Self::Rejected(message.clone()),
            Some(Self::Conversion(message)) => Self::Conversion(message.clone()),
            Some(Self::Download(message)) => Self::Download(message.clone()),
            _ => Self::Framework(error.into()),
        }
    }
}
