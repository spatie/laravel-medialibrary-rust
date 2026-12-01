use crate::Conversion;
use std::{collections::BTreeMap, sync::Arc};

#[derive(Debug)]
pub struct FileInfo<'a> {
    pub file_name: &'a str,
    pub mime_type: &'a str,
    pub size: u64,
}

pub type FileFilter = Arc<dyn Fn(&FileInfo<'_>) -> bool + Send + Sync>;

/// Collection rules and conversions. Register the completed definition on the library.
#[must_use]
#[derive(Clone, serde::Deserialize)]
pub struct Collection {
    pub name: String,
    pub disk: Option<String>,
    pub conversions_disk: Option<String>,
    #[serde(default)]
    pub mime_types: Vec<String>,
    #[serde(skip)]
    pub accepts: Option<FileFilter>,
    pub keep_latest: Option<std::num::NonZeroUsize>,
    #[serde(default)]
    pub responsive: bool,
    #[serde(default)]
    pub fallback_urls: BTreeMap<String, String>,
    #[serde(default)]
    pub fallback_paths: BTreeMap<String, String>,
    #[serde(default)]
    pub conversions: Vec<Conversion>,
}

impl Collection {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            disk: None,
            conversions_disk: None,
            mime_types: Vec::new(),
            accepts: None,
            keep_latest: None,
            responsive: false,
            fallback_urls: BTreeMap::new(),
            fallback_paths: BTreeMap::new(),
            conversions: Vec::new(),
        }
    }
    pub fn use_disk(mut self, name: impl Into<String>) -> Self {
        self.disk = Some(name.into());
        self
    }
    pub fn store_conversions_on_disk(mut self, name: impl Into<String>) -> Self {
        self.conversions_disk = Some(name.into());
        self
    }
    pub fn accepts_mime_types(
        mut self,
        types: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        self.mime_types = types.into_iter().map(Into::into).collect();
        self
    }
    pub fn accepts_file(
        mut self,
        filter: impl Fn(&FileInfo<'_>) -> bool + Send + Sync + 'static,
    ) -> Self {
        self.accepts = Some(Arc::new(filter));
        self
    }
    pub fn single_file(self) -> Self {
        self.only_keep_latest(std::num::NonZeroUsize::MIN)
    }
    pub fn only_keep_latest(mut self, count: std::num::NonZeroUsize) -> Self {
        self.keep_latest = Some(count);
        self
    }
    pub fn with_responsive_images(mut self) -> Self {
        self.responsive = true;
        self
    }
    pub fn use_fallback_url(
        mut self,
        conversion: impl Into<String>,
        url: impl Into<String>,
    ) -> Self {
        self.fallback_urls.insert(conversion.into(), url.into());
        self
    }
    pub fn use_fallback_path(
        mut self,
        conversion: impl Into<String>,
        path: impl Into<String>,
    ) -> Self {
        self.fallback_paths.insert(conversion.into(), path.into());
        self
    }
    pub fn conversion(mut self, conversion: Conversion) -> Self {
        self.conversions.push(conversion);
        self
    }
}
