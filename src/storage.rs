use crate::{Error, Media, Result};
use futures_util::{TryStreamExt, future::BoxFuture};
use laravel::http::client::Client;
use std::{
    collections::BTreeSet,
    io::{Read, Seek},
    sync::Arc,
    time::Duration,
};
use tokio::io::AsyncWriteExt;

pub trait PathGenerator: Send + Sync {
    fn directory(&self, media: &Media) -> String;
    fn conversions_directory(&self, media: &Media) -> String {
        format!("{}/conversions", self.directory(media))
    }
    fn responsive_directory(&self, media: &Media) -> String {
        format!("{}/responsive-images", self.directory(media))
    }
}

#[derive(Default)]
pub struct DefaultPathGenerator {
    pub prefix: String,
}
impl PathGenerator for DefaultPathGenerator {
    fn directory(&self, media: &Media) -> String {
        if self.prefix.is_empty() {
            media.id.to_string()
        } else {
            format!("{}/{}", self.prefix.trim_matches('/'), media.id)
        }
    }
}

pub trait FileNamer: Send + Sync {
    fn original_file_name(&self, name: &str) -> String {
        name.into()
    }
    fn conversion_file_name(&self, media: &Media, conversion: &str, extension: &str) -> String;
    fn responsive_file_name(
        &self,
        media: &Media,
        conversion: &str,
        width: u32,
        height: u32,
    ) -> String {
        let name = self.conversion_file_name(media, conversion, "jpg");
        let stem = name.strip_suffix(".jpg").unwrap_or(&name);
        format!("{stem}-{width}x{height}.jpg")
    }
    fn download_file_name(&self, media: &Media) -> String {
        media.file_name.clone()
    }
    /// PHP stores dimensions and the conversion name in responsive filenames.
    fn php_responsive_file_name(
        &self,
        media: &Media,
        conversion: &str,
        width: u32,
        height: u32,
        extension: &str,
    ) -> String {
        let stem = std::path::Path::new(&media.file_name)
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy();
        let conversion = if conversion.is_empty() {
            "media_library_original"
        } else {
            conversion
        };
        format!("{stem}___{conversion}_{width}_{height}.{extension}")
    }
}
pub struct DefaultFileNamer;
impl FileNamer for DefaultFileNamer {
    fn conversion_file_name(&self, media: &Media, conversion: &str, extension: &str) -> String {
        let stem = std::path::Path::new(&media.file_name)
            .file_stem()
            .unwrap_or_default()
            .to_string_lossy();
        format!("{stem}-{conversion}.{extension}")
    }
}

pub trait FileRemover: Send + Sync {
    fn remove<'a>(&'a self, media: &'a Media) -> BoxFuture<'a, Result<()>>;
}

/// Apply per-object visibility after a successful write or copy, before publishing its row.
pub trait UploadVisibility: Send + Sync {
    fn apply<'a>(&'a self, disk: &'a str, path: &'a str) -> BoxFuture<'a, Result<()>>;
}

/// Opt selected S3 disks into public-read object ACLs. Other disks remain unchanged.
#[cfg(feature = "s3")]
#[derive(Default)]
pub struct S3PublicVisibility {
    disks: std::collections::BTreeMap<String, (aws_sdk_s3::Client, String)>,
}

#[cfg(feature = "s3")]
impl S3PublicVisibility {
    pub fn new() -> Self {
        Self::default()
    }
    /// Use the same bucket, endpoint and credentials as the Laravel storage disk.
    pub fn disk(
        mut self,
        name: impl Into<String>,
        client: aws_sdk_s3::Client,
        bucket: impl Into<String>,
    ) -> Self {
        self.disks.insert(name.into(), (client, bucket.into()));
        self
    }
}

#[cfg(feature = "s3")]
impl UploadVisibility for S3PublicVisibility {
    fn apply<'a>(&'a self, disk: &'a str, path: &'a str) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            if let Some((client, bucket)) = self.disks.get(disk) {
                client
                    .put_object_acl()
                    .bucket(bucket)
                    .key(path)
                    .acl(aws_sdk_s3::types::ObjectCannedAcl::PublicRead)
                    .send()
                    .await
                    .map_err(|error| {
                        Error::Invalid(format!("setting S3 public visibility failed: {error}"))
                    })?;
            }
            Ok(())
        })
    }
}

pub struct ExactFileRemover;
impl FileRemover for ExactFileRemover {
    fn remove<'a>(&'a self, media: &'a Media) -> BoxFuture<'a, Result<()>> {
        Box::pin(async move {
            let paths: BTreeSet<_> = std::iter::once((&media.disk, &media.original_path))
                .chain(
                    media
                        .generated_conversions
                        .values()
                        .map(|path| (&media.conversions_disk, path)),
                )
                .chain(
                    media
                        .responsive_images
                        .values()
                        .flatten()
                        .map(|image| (&media.conversions_disk, &image.path)),
                )
                .collect();
            for (disk, path) in paths {
                laravel::storage::disk(disk)?.delete(path).await?;
            }
            Ok(())
        })
    }
}

pub trait UrlGenerator: Send + Sync {
    fn url(&self, disk: &str, path: &str, version: Option<u64>) -> Result<String>;
    fn temporary_url(&self, _disk: &str, _path: &str, _expires_at: u64) -> Result<String> {
        Err(Error::Invalid(
            "temporary URLs require a signing adapter".into(),
        ))
    }

    /// Sign a responsive image's saved storage path, with an expiry in Unix seconds.
    /// Return `None` to use the storage disk. A supplied result, including an error,
    /// always takes precedence over disk signing.
    fn responsive_image_temporary_url(
        &self,
        _disk: &str,
        _path: &str,
        _expires_at: u64,
        _options: &[(&str, &str)],
    ) -> Option<Result<String>> {
        None
    }
}

pub(crate) fn validate_path(path: &str) -> Result<()> {
    if path.is_empty()
        || path.starts_with('/')
        || path.contains(['\\', '\0'])
        || (cfg!(windows) && path.contains(':'))
        || path.split('/').any(|part| {
            part.is_empty() || part == "." || part == ".." || part.chars().any(char::is_control)
        })
    {
        return Err(Error::Invalid(format!("unsafe storage path: {path}")));
    }
    Ok(())
}

/// Removes invisible Unicode characters (category `C`), as PHP's default sanitizer does.
/// A right-to-left override would otherwise let `photo\u{202E}gpj.txt` display as `phototxt.jpg`.
pub(crate) fn strip_invisible_characters(name: &str) -> std::borrow::Cow<'_, str> {
    static INVISIBLE: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"\p{C}+").expect("the pattern is a valid regular expression")
    });
    INVISIBLE.replace_all(name, "")
}

pub(crate) fn validate_file_name(name: &str) -> Result<()> {
    validate_path(name)?;
    if name.contains('/') {
        return Err(Error::Invalid(
            "file names cannot contain directories".into(),
        ));
    }
    Ok(())
}

pub trait Downloader: Send + Sync + 'static {
    fn download(&self, url: &str, maximum: u64) -> Result<(String, Vec<u8>)>;
    fn stream(&self, url: &str, maximum: u64) -> Result<(String, Box<dyn Read + Send>)> {
        let (name, bytes) = self.download(url, maximum)?;
        Ok((name, Box::new(std::io::Cursor::new(bytes))))
    }

    /// Fetch into an owned temporary file. Existing synchronous implementations run off-thread.
    /// Async downloaders may override this method; ingestion also checks the final file size.
    fn fetch(
        self: Arc<Self>,
        url: String,
        maximum: u64,
    ) -> BoxFuture<'static, Result<(String, tempfile::NamedTempFile)>> {
        Box::pin(async move {
            tokio::task::spawn_blocking(move || {
                let (name, reader) = self.stream(&url, maximum)?;
                Ok((name, crate::input::spool(reader, maximum)?))
            })
            .await
            .map_err(|error| Error::Download(error.to_string()))?
        })
    }
}

/// HTTP(S) downloads with certificate verification, a size cap and a total timeout.
/// Async ingestion uses Laravel's dedicated client, including native HTTP fakes and tracing.
/// Direct `download` and `stream` calls remain synchronous.
/// Applications accepting untrusted URLs should inject a downloader with their SSRF policy.
#[derive(Default)]
pub struct HttpDownloader {
    client: Client,
}
impl Downloader for HttpDownloader {
    fn download(&self, url: &str, maximum: u64) -> Result<(String, Vec<u8>)> {
        let (name, mut reader) = self.stream(url, maximum)?;
        let mut bytes = Vec::new();
        reader.read_to_end(&mut bytes)?;
        if bytes.len() as u64 > maximum {
            return Err(Error::TooBig {
                actual: bytes.len() as u64,
                maximum,
            });
        }
        Ok((name, bytes))
    }
    fn stream(&self, url: &str, maximum: u64) -> Result<(String, Box<dyn Read + Send>)> {
        let (url, name) = download_url(url)?;
        let client = reqwest::blocking::Client::builder()
            .timeout(std::time::Duration::from_secs(30))
            .build()
            .map_err(|error| Error::Download(error.to_string()))?;
        let response = client
            .get(url)
            .send()
            .and_then(reqwest::blocking::Response::error_for_status)
            .map_err(|error| Error::Download(error.to_string()))?;
        Ok((name, Box::new(response.take(maximum.saturating_add(1)))))
    }

    fn fetch(
        self: Arc<Self>,
        url: String,
        maximum: u64,
    ) -> BoxFuture<'static, Result<(String, tempfile::NamedTempFile)>> {
        Box::pin(async move {
            let (url, name) = download_url(&url)?;
            tokio::time::timeout(Duration::from_secs(30), async {
                let response = self
                    .client
                    .get(url.as_str())
                    .stream()
                    .await
                    .map_err(|error| Error::Download(error.to_string()))?;
                if response.failed() {
                    return Err(Error::Download(format!(
                        "HTTP status {}",
                        response.status()
                    )));
                }
                let mut chunks = response.chunks();
                let mut temporary = tempfile::NamedTempFile::new()?;
                let mut file = tokio::fs::File::from_std(temporary.reopen()?);
                let mut size = 0_u64;
                while let Some(chunk) = chunks
                    .try_next()
                    .await
                    .map_err(|error| Error::Download(error.to_string()))?
                {
                    size = size.saturating_add(chunk.len() as u64);
                    if size > maximum {
                        return Err(Error::TooBig {
                            actual: size,
                            maximum,
                        });
                    }
                    file.write_all(&chunk).await?;
                }
                file.flush().await?;
                drop(file);
                temporary.rewind()?;
                Ok((name, temporary))
            })
            .await
            .map_err(|error| Error::Download(error.to_string()))?
        })
    }
}

fn download_url(url: &str) -> Result<(url::Url, String)> {
    let url = url::Url::parse(url).map_err(|error| Error::Download(error.to_string()))?;
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err(Error::Download(
            "only HTTP(S) URLs without credentials are allowed".into(),
        ));
    }
    let name = url
        .path_segments()
        .and_then(Iterator::last)
        .filter(|name| !name.is_empty())
        .unwrap_or("download")
        .to_owned();
    Ok((url, name))
}
