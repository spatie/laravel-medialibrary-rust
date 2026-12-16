use crate::Scheduling;
use laravel::config::Env;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub disk: String,
    pub conversions_disk: Option<String>,
    pub max_file_size: u64,
    pub disallowed_extensions: Vec<String>,
    pub allowed_extensions: Option<Vec<String>>,
    pub queue_connection: Option<String>,
    pub queue_name: String,
    pub queue_conversions_by_default: bool,
    pub responsive_images_scheduling: Scheduling,
    pub version_urls: bool,
    pub tiny_placeholders: bool,
    /// Default lifetime of temporary responsive image URLs, in minutes.
    #[serde(default = "default_temporary_url_lifetime")]
    pub temporary_url_default_lifetime: u64,
}

fn default_temporary_url_lifetime() -> u64 {
    5
}

impl Default for Config {
    fn default() -> Self {
        Self {
            disk: "public".into(),
            conversions_disk: None,
            max_file_size: 10 * 1024 * 1024,
            disallowed_extensions: [
                "php", "php3", "php4", "php5", "php6", "php7", "php8", "phtml", "phtm", "pht",
                "phps", "phar", "shtml", "shtm", "stm", "htaccess", "htpasswd", "cgi", "pl", "asp",
                "aspx", "jsp", "jspx", "py", "sh", "exe", "bat", "cmd", "com",
            ]
            .map(str::to_owned)
            .to_vec(),
            allowed_extensions: None,
            queue_connection: None,
            queue_name: "media".into(),
            queue_conversions_by_default: true,
            responsive_images_scheduling: Scheduling::Queued,
            version_urls: false,
            tiny_placeholders: true,
            temporary_url_default_lifetime: default_temporary_url_lifetime(),
        }
    }
}

impl Config {
    /// Native environment reads retain validation errors for application startup.
    pub fn from_env(env: &Env) -> Self {
        let mut config = Self::default();
        config.disk = env.get("MEDIA_DISK").unwrap_or(config.disk);
        config.conversions_disk = env.get("MEDIA_CONVERSIONS_DISK");
        config.max_file_size = env
            .get("MEDIA_MAX_FILE_SIZE")
            .unwrap_or(config.max_file_size);
        config.queue_connection = env.get("MEDIA_QUEUE_CONNECTION");
        config.queue_name = env.get("MEDIA_QUEUE").unwrap_or(config.queue_name);
        config.queue_conversions_by_default = env
            .get("QUEUE_CONVERSIONS_BY_DEFAULT")
            .unwrap_or(config.queue_conversions_by_default);
        config.version_urls = env.get("MEDIA_VERSION_URLS").unwrap_or(config.version_urls);
        config.tiny_placeholders = env
            .get("MEDIA_TINY_PLACEHOLDERS")
            .unwrap_or(config.tiny_placeholders);
        config.temporary_url_default_lifetime = env
            .get("MEDIA_TEMPORARY_URL_DEFAULT_LIFETIME")
            .unwrap_or(config.temporary_url_default_lifetime);
        config
    }
}
