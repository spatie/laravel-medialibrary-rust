//! Associate files with Laravel models, storage disks, events and queued jobs.
#![doc = include_str!("../README.md")]

mod archive;
mod collection;
mod config;
mod conversion;
mod error;
mod events;
mod generators;
mod input;
mod jobs;
mod library;
mod media;
mod native;
mod php;
mod repository;
mod storage;
pub mod uploads;

#[cfg(feature = "s3")]
pub use aws_sdk_s3;
pub use collection::{Collection, FileInfo};
pub use config::Config;
pub use conversion::{
    BlurredPlaceholder, Border, Conversion, FileSizeOptimizedWidthCalculator, Fit, ImageProcessor,
    Manipulation, OutputFormat, Overlay, Position, RasterProcessor, Scheduling,
    TinyPlaceholderGenerator, Unit, WidthCalculator,
};
pub use error::{Error, Result};
pub use events::{CollectionCleared, ConversionCompleted, ConversionWillStart, MediaEvent};
pub use generators::{GeneratingProcessor, GeneratorKind, ImageGenerator, NativeImageGenerator};
pub use jobs::MediaJob;
pub use library::{
    FileAdder, HasMedia, MaintenanceReport, MediaLibrary, Selection, service_provider,
};
pub use media::{Download, Media, MediaRecord, ModelKey, ModelRef, ResponsiveImage};
pub use native::NativeProcessor;
pub use php::{PhpMediaModel, PhpMediaRecord, PhpStringMediaRecord};
pub use repository::{MediaModel, Repository};
#[cfg(feature = "s3")]
pub use storage::S3PublicVisibility;
pub use storage::{
    DefaultFileNamer, DefaultPathGenerator, DiskProvider, Downloader, ExactFileRemover, FileNamer,
    FileRemover, HttpDownloader, PathGenerator, ResolvedDisk, UploadVisibility, UrlGenerator,
};
