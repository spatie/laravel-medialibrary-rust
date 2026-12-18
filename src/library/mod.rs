use crate::{
    Collection, Config, Conversion, DefaultFileNamer, DefaultPathGenerator, DiskProvider, Download,
    Downloader, Error, FileInfo, FileNamer, FileRemover, HttpDownloader, ImageProcessor, Media,
    MediaEvent, MediaRecord, ModelKey, ModelRef, PathGenerator, RasterProcessor, ResolvedDisk,
    ResponsiveImage, Result, Scheduling, UrlGenerator,
    conversion::{
        BlurredPlaceholder, FileSizeOptimizedWidthCalculator, TinyPlaceholderGenerator,
        WidthCalculator,
    },
    input::Input,
    jobs::CleanupMedia,
    repository::{MediaModel, ModelRepository, Repository},
    storage::{validate_file_name, validate_path},
};
use laravel::container::Inject;
use laravel::{db, storage};
use serde::Serialize;
use serde_json::{Value, json};
use spatie_package_tools::Package;
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{Read, Seek, Write},
    path::{Path, PathBuf},
    sync::Arc,
};

mod conversions;
mod copy;
mod file_adder;
mod ingestion;
mod maintenance;
mod output;
mod records;
pub use maintenance::{MaintenanceReport, Selection};

/// Register media defaults, embedded migrations and assets, maintenance commands and the library.
/// Call `.without_migrations()` when the application owns the schema.
pub fn service_provider() -> Package<Config> {
    Package::<Config>::new("media-library")
        .config(|config, env| {
            config.set(Config::from_env(env));
        })
        .migrations(spatie_package_tools::migrations!("migrations"))
        .command::<maintenance::Clear>()
        .command::<maintenance::Regenerate>()
        .command::<maintenance::Clean>()
        .register(|app| {
            app.routing()
                .assets("media-library", laravel::embed!("resources"));
            app.singleton(|app| async move { Ok(MediaLibrary::from_config(app.config())) });
        })
}

/// Register collections and conversions on a real framework model.
pub trait HasMedia: laravel::model::Model {
    fn media_owner(&self) -> Result<ModelRef> {
        ModelRef::from_model(self)
    }
    fn media_collections(&self) -> Vec<Collection> {
        Vec::new()
    }
    fn media_conversions(&self, _media: Option<&Media>) -> Vec<Conversion> {
        Vec::new()
    }
}

type ModelConversions = Arc<dyn Fn(&Media) -> Vec<Conversion> + Send + Sync>;

/// Application-scoped media services. Configuration methods mutate this instance and chain.
#[derive(Clone)]
pub struct MediaLibrary {
    pub config: Config,
    repository: Arc<dyn Repository>,
    pub(crate) conversion_job: Option<crate::jobs::ConversionJobFactory>,
    pub(crate) responsive_job: Option<crate::jobs::ResponsiveJobFactory>,
    collections: BTreeMap<(String, String), Collection>,
    conversions: BTreeMap<String, Vec<Conversion>>,
    model_conversions: BTreeMap<(String, ModelKey), ModelConversions>,
    path_generator: Arc<dyn PathGenerator>,
    file_namer: Arc<dyn FileNamer>,
    file_remover: Option<Arc<dyn FileRemover>>,
    disk_provider: Option<Arc<dyn DiskProvider>>,
    url_generator: Option<Arc<dyn UrlGenerator>>,
    processor: Arc<dyn ImageProcessor>,
    downloader: Arc<dyn Downloader>,
    width_calculator: Arc<dyn WidthCalculator>,
    placeholder: Arc<dyn TinyPlaceholderGenerator>,
    visibility: Option<Arc<dyn crate::UploadVisibility>>,
}
impl Default for MediaLibrary {
    fn default() -> Self {
        Self {
            config: Config::default(),
            repository: Arc::new(ModelRepository::<MediaRecord>(std::marker::PhantomData)),
            conversion_job: None,
            responsive_job: None,
            collections: BTreeMap::new(),
            conversions: BTreeMap::new(),
            model_conversions: BTreeMap::new(),
            path_generator: Arc::new(DefaultPathGenerator::default()),
            file_namer: Arc::new(DefaultFileNamer),
            file_remover: None,
            disk_provider: None,
            url_generator: None,
            processor: Arc::new(RasterProcessor),
            downloader: Arc::new(HttpDownloader::default()),
            width_calculator: Arc::new(FileSizeOptimizedWidthCalculator),
            placeholder: Arc::new(BlurredPlaceholder),
            visibility: None,
        }
    }
}
impl MediaLibrary {
    pub fn new() -> Self {
        Self::default()
    }
    /// Apply visibility to original, conversion, responsive and renamed files.
    pub fn upload_visibility(
        &mut self,
        visibility: impl crate::UploadVisibility + 'static,
    ) -> &mut Self {
        self.visibility = Some(Arc::new(visibility));
        self
    }
    async fn apply_visibility(&self, disk: &str, path: &str) -> Result<()> {
        if let Some(visibility) = &self.visibility {
            visibility.apply(disk, path).await?;
        }
        Ok(())
    }
    /// Use an existing PHP v11 table. This does not register or run migrations.
    pub fn use_php_media_model<M: crate::PhpMediaModel>(&mut self) -> Result<&mut Self> {
        if M::META.connection.is_some() {
            return Err(Error::Invalid(
                "media models must use the default transaction connection".into(),
            ));
        }
        self.repository = Arc::new(crate::php::PhpRepository::<M> {
            model: std::marker::PhantomData,
        });
        Ok(self)
    }
    /// Replace persistence for custom schemas or model lifecycles.
    pub fn repository(&mut self, repository: impl Repository + 'static) -> &mut Self {
        self.repository = Arc::new(repository);
        self
    }

    fn hydrate(&self, mut media: Media) -> Media {
        if !self.repository.uses_php_paths() {
            return media;
        }
        media.original_path = format!(
            "{}/{}",
            self.path_generator.directory(&media),
            media.file_name
        );
        let definitions = self.conversions_for(&media);
        let paths = media
            .generated_conversions
            .keys()
            .map(|name| {
                let conversion = definitions
                    .iter()
                    .find(|conversion| conversion.name == *name);
                let extension = match conversion {
                    Some(conversion) => conversion
                        .kept_original_format(&media.file_name)
                        .map_or(conversion.format.extension(), |(_, extension)| extension),
                    None => "jpg",
                };
                (
                    name.clone(),
                    format!(
                        "{}/{}",
                        self.path_generator.conversions_directory(&media),
                        self.file_namer
                            .conversion_file_name(&media, name, extension)
                    ),
                )
            })
            .collect();
        media.generated_conversions = paths;
        let directory = self.path_generator.responsive_directory(&media);
        for images in media.responsive_images.values_mut() {
            for image in images {
                image.path = format!("{directory}/{}", image.path);
            }
        }
        media
    }

    async fn media_page(&self, after: i64) -> Result<Vec<Media>> {
        Ok(self
            .repository
            .page(after)
            .await?
            .into_iter()
            .map(|media| self.hydrate(media))
            .collect())
    }
    /// Construct from the final application section, including provider environment defaults.
    pub fn from_config(config: &laravel::config::Config) -> Self {
        Self {
            config: config.section::<Config>().clone(),
            ..Self::default()
        }
    }
    /// Bind before resolving jobs; register the configured library in application services too.
    pub fn use_media_model<M: MediaModel>(&mut self) -> Result<&mut Self> {
        if M::META.connection.is_some() {
            return Err(Error::Invalid(
                "media models must use the default transaction connection".into(),
            ));
        }
        self.repository = Arc::new(ModelRepository::<M>(std::marker::PhantomData));
        Ok(self)
    }
    pub fn path_generator(&mut self, generator: impl PathGenerator + 'static) -> &mut Self {
        self.path_generator = Arc::new(generator);
        self
    }
    pub fn file_namer(&mut self, namer: impl FileNamer + 'static) -> &mut Self {
        self.file_namer = Arc::new(namer);
        self
    }
    pub fn disk_provider(&mut self, provider: impl DiskProvider + 'static) -> &mut Self {
        self.disk_provider = Some(Arc::new(provider));
        self
    }
    pub(crate) async fn pin_disk(&self, name: &str) -> Result<String> {
        let pinned = match &self.disk_provider {
            Some(provider) => provider.pin(name).await?,
            None => name.to_owned(),
        };
        if pinned.is_empty() {
            return Err(Error::Invalid("disk name cannot be empty".into()));
        }
        Ok(pinned)
    }
    pub(crate) async fn resolve_disk(&self, name: &str) -> Result<ResolvedDisk> {
        let mut resolved = match &self.disk_provider {
            Some(provider) => provider.resolve(name).await?,
            None => ResolvedDisk::new(storage::disk(name)?),
        };
        resolved.prefix = resolved.normalized_prefix()?;
        Ok(resolved)
    }
    pub fn file_remover(&mut self, remover: impl FileRemover + 'static) -> &mut Self {
        self.file_remover = Some(Arc::new(remover));
        self
    }
    pub(crate) async fn remove_files(&self, media: &Media) -> Result<()> {
        if let Some(remover) = &self.file_remover {
            remover.remove(media).await
        } else {
            self.remove_exact_files(media).await
        }
    }
    pub(crate) async fn remove_exact_files(&self, media: &Media) -> Result<()> {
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
            self.resolve_disk(disk).await?.delete(path).await?;
        }
        Ok(())
    }
    pub fn url_generator(&mut self, generator: impl UrlGenerator + 'static) -> &mut Self {
        self.url_generator = Some(Arc::new(generator));
        self
    }
    pub fn image_processor(&mut self, processor: impl ImageProcessor + 'static) -> &mut Self {
        self.processor = Arc::new(processor);
        self
    }
    pub fn downloader(&mut self, downloader: impl Downloader + 'static) -> &mut Self {
        self.downloader = Arc::new(downloader);
        self
    }
    pub fn width_calculator(&mut self, calculator: impl WidthCalculator + 'static) -> &mut Self {
        self.width_calculator = Arc::new(calculator);
        self
    }
    pub fn placeholder_generator(
        &mut self,
        generator: impl TinyPlaceholderGenerator + 'static,
    ) -> &mut Self {
        self.placeholder = Arc::new(generator);
        self
    }
    pub fn register_collection(
        &mut self,
        kind: impl Into<String>,
        collection: Collection,
    ) -> &mut Self {
        self.collections
            .insert((kind.into(), collection.name.clone()), collection);
        self
    }
    pub fn register_conversion(
        &mut self,
        kind: impl Into<String>,
        conversion: Conversion,
    ) -> &mut Self {
        self.conversions
            .entry(kind.into())
            .or_default()
            .push(conversion);
        self
    }
    pub fn register_model<M: HasMedia>(&mut self, model: &M) -> Result<&mut Self> {
        let owner = model.media_owner()?;
        for collection in model.media_collections() {
            self.register_collection(&owner.kind, collection);
        }
        let model = model.clone();
        self.model_conversions.insert(
            (owner.kind, owner.id),
            Arc::new(move |media| model.media_conversions(Some(media))),
        );
        Ok(self)
    }
    pub fn registered_collections(&self, owner: &ModelRef) -> Vec<&Collection> {
        self.collections
            .iter()
            .filter(|((kind, _), _)| kind == &owner.kind)
            .map(|(_, collection)| collection)
            .collect()
    }
    fn collection(&self, owner: &ModelRef, name: &str) -> Collection {
        self.collections
            .get(&(owner.kind.clone(), name.into()))
            .cloned()
            .unwrap_or_else(|| Collection::new(name))
    }
    async fn event(&self, name: &str, media: &Media) -> Result<()> {
        MediaEvent {
            name: name.into(),
            media: media.clone(),
        }
        .dispatch()
        .await?;
        Ok(())
    }
}

/// A pending file association. Nothing is stored until `to_media_collection` is awaited.
#[must_use]
pub struct FileAdder<'a> {
    library: &'a MediaLibrary,
    owner: ModelRef,
    file_name: String,
    input: Input,
    name: Option<String>,
    custom_properties: Value,
    manipulations: BTreeMap<String, Vec<crate::Manipulation>>,
    php_manipulations: Option<Value>,
    source: Option<PathBuf>,
    disk_source: Option<(ResolvedDisk, String)>,
    preserve: bool,
    copy_conversions_from: Option<Media>,
    conversions_disk: Option<String>,
    responsive: bool,
    order: Option<i64>,
    uuid: Option<uuid::Uuid>,
}

fn now() -> u64 {
    laravel::now().timestamp().as_second().max(0) as u64
}
