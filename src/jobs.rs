use crate::{Config, Conversion, Error, Media, MediaLibrary, Result};
use futures_util::future::BoxFuture;
use laravel::container::Inject;
use std::sync::Arc;

pub(crate) type ConversionJobFactory =
    Arc<dyn Fn(i64, Conversion, bool, Config) -> BoxFuture<'static, Result<()>> + Send + Sync>;
pub(crate) type ResponsiveJobFactory =
    Arc<dyn Fn(i64, bool, Config) -> BoxFuture<'static, Result<()>> + Send + Sync>;

async fn run_job<J: laravel::queue::Job>(job: J, queued: bool, config: Config) -> Result<()> {
    if queued {
        let mut pending = laravel::queue::dispatch(job)
            .on_queue(J::options().queue.unwrap_or(&config.queue_name));
        if let Some(connection) = config.queue_connection {
            pending = pending.on_connection(connection);
        }
        pending.await?;
    } else {
        laravel::queue::dispatch_sync(job).await?;
    }
    Ok(())
}

impl MediaLibrary {
    /// Select a native job type. Its own queue/retry/timeout/middleware options are retained.
    /// The package's queue connection applies; inline work uses native `dispatch_sync`.
    pub fn conversion_job<J: laravel::queue::Job>(
        &mut self,
        make: impl Fn(i64, Conversion) -> J + Send + Sync + 'static,
    ) -> &mut Self {
        self.conversion_job = Some(Arc::new(move |id, conversion, queued, config| {
            Box::pin(run_job(make(id, conversion), queued, config))
        }));
        self
    }
    pub fn responsive_job<J: laravel::queue::Job>(
        &mut self,
        make: impl Fn(i64) -> J + Send + Sync + 'static,
    ) -> &mut Self {
        self.responsive_job = Some(Arc::new(move |id, queued, config| {
            Box::pin(run_job(make(id), queued, config))
        }));
        self
    }
    pub(crate) async fn dispatch_conversion(&self, id: i64, conversion: Conversion) -> Result<()> {
        if let Some(make) = &self.conversion_job {
            return make(id, conversion, true, self.config.clone()).await;
        }
        self.dispatch_job(MediaJob {
            media_id: id,
            conversion: Some(conversion),
            responsive: false,
        })
        .await
    }
    pub(crate) async fn dispatch_responsive(&self, id: i64) -> Result<()> {
        if let Some(make) = &self.responsive_job {
            return make(id, true, self.config.clone()).await;
        }
        self.dispatch_job(MediaJob {
            media_id: id,
            conversion: None,
            responsive: true,
        })
        .await
    }
    pub(crate) async fn run_conversion(&self, id: i64, conversion: Conversion) -> Result<()> {
        if let Some(make) = &self.conversion_job {
            return make(id, conversion, false, self.config.clone()).await;
        }
        self.perform_conversion(id, &conversion).await
    }
    pub(crate) async fn run_responsive(&self, id: i64) -> Result<()> {
        if let Some(make) = &self.responsive_job {
            return make(id, false, self.config.clone()).await;
        }
        self.generate_responsive_images(id, "").await
    }
    pub(crate) async fn dispatch_job(&self, job: impl laravel::queue::Job) -> crate::Result<()> {
        let mut pending = laravel::queue::dispatch(job).on_queue(&self.config.queue_name);
        if let Some(connection) = &self.config.queue_connection {
            pending = pending.on_connection(connection);
        }
        pending.await?;
        Ok(())
    }
}

/// Native serialized jobs; the framework owns retries, transactions and workers.
#[derive(laravel::queue::Queueable)]
pub struct MediaJob {
    pub media_id: i64,
    pub conversion: Option<Conversion>,
    pub responsive: bool,
}

#[laravel::queue::job(name = "medialibrary.convert", tries = 3, backoff = 5.seconds())]
impl MediaJob {
    async fn handle(self, library: Inject<MediaLibrary>) -> laravel::Result<()> {
        match library.find(self.media_id).await {
            Err(Error::NotFound(_)) => return Ok(()),
            Err(error) => return Err(error.into()),
            Ok(_) => (),
        }
        if let Some(conversion) = self.conversion {
            library
                .perform_conversion(self.media_id, &conversion)
                .await?;
        } else if self.responsive {
            library
                .generate_responsive_images(self.media_id, "")
                .await?;
        }
        Ok(())
    }
}

#[derive(laravel::queue::Queueable)]
pub(crate) struct CleanupMedia {
    pub media: Media,
}

#[laravel::queue::job(name = "medialibrary.cleanup", tries = 5, backoff = 5.seconds())]
impl CleanupMedia {
    async fn handle(self, library: Inject<MediaLibrary>) -> laravel::Result<()> {
        library.remove_files(&self.media).await?;
        Ok(())
    }
}
