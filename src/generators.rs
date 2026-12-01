use crate::{Conversion, ImageProcessor, RasterProcessor, Result};
use std::{path::PathBuf, process::Command, sync::Arc, time::Duration};

/// Turn a non-raster source into a raster image before applying a conversion.
pub trait ImageGenerator: Send + Sync {
    fn supports(&self, mime: &str) -> bool;
    fn generate(&self, bytes: &[u8], mime: &str, conversion: &Conversion) -> Result<Vec<u8>>;
}

/// Tries explicitly registered generators before the built-in raster processor.
#[must_use]
#[derive(Default)]
pub struct GeneratingProcessor {
    generators: Vec<Arc<dyn ImageGenerator>>,
}
impl GeneratingProcessor {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn with_generator(mut self, generator: impl ImageGenerator + 'static) -> Self {
        self.generators.push(Arc::new(generator));
        self
    }
}
impl ImageProcessor for GeneratingProcessor {
    fn supports(&self, mime: &str) -> bool {
        RasterProcessor.supports(mime)
            || self
                .generators
                .iter()
                .any(|generator| generator.supports(mime))
    }
    fn convert(&self, bytes: &[u8], mime: &str, conversion: &Conversion) -> Result<Vec<u8>> {
        if let Some(generator) = self
            .generators
            .iter()
            .find(|generator| generator.supports(mime))
        {
            let raster = generator.generate(bytes, mime, conversion)?;
            RasterProcessor.convert(&raster, "image/png", conversion)
        } else {
            RasterProcessor.convert(bytes, mime, conversion)
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub enum GeneratorKind {
    Pdf,
    Svg,
    Video,
    Avif,
}

/// Explicit opt-in native programs. Install and sandbox these for untrusted input.
/// Arguments are passed directly, never through a shell. Child processes have a deadline.
pub struct NativeImageGenerator {
    pub kind: GeneratorKind,
    pub binary: PathBuf,
    pub timeout: Duration,
}
impl NativeImageGenerator {
    pub fn new(kind: GeneratorKind) -> Self {
        Self {
            kind,
            binary: match kind {
                GeneratorKind::Pdf => "pdftoppm",
                GeneratorKind::Video => "ffmpeg",
                GeneratorKind::Svg | GeneratorKind::Avif => "magick",
            }
            .into(),
            timeout: Duration::from_secs(60),
        }
    }
}
impl ImageGenerator for NativeImageGenerator {
    fn supports(&self, mime: &str) -> bool {
        match self.kind {
            GeneratorKind::Pdf => mime == "application/pdf",
            GeneratorKind::Svg => mime == "image/svg+xml",
            GeneratorKind::Video => mime.starts_with("video/"),
            GeneratorKind::Avif => mime == "image/avif",
        }
    }
    fn generate(&self, bytes: &[u8], _mime: &str, conversion: &Conversion) -> Result<Vec<u8>> {
        conversion.validate()?;
        let temporary = tempfile::tempdir()?;
        let extension = match self.kind {
            GeneratorKind::Pdf => "pdf",
            GeneratorKind::Svg => "svg",
            GeneratorKind::Video => "video",
            GeneratorKind::Avif => "avif",
        };
        let input = temporary.path().join(format!("input.{extension}"));
        let output = temporary.path().join("output.png");
        std::fs::write(&input, bytes)?;
        let mut command = Command::new(&self.binary);
        match self.kind {
            GeneratorKind::Pdf => {
                command
                    .args([
                        "-f",
                        &conversion.pdf_page.to_string(),
                        "-l",
                        &conversion.pdf_page.to_string(),
                        "-singlefile",
                        "-scale-to",
                        "4096",
                        "-png",
                    ])
                    .arg(&input)
                    .arg(temporary.path().join("output"));
            }
            GeneratorKind::Video => {
                command.args(["-nostdin","-v","error","-ss",&conversion.video_second.to_string(),"-i"]).arg(&input).args(["-frames:v","1","-vf","scale=w='min(4096,iw)':h='min(4096,ih)':force_original_aspect_ratio=decrease","-y"]).arg(&output);
            }
            GeneratorKind::Svg | GeneratorKind::Avif => {
                command
                    .args(["-limit", "memory", "256MiB", "-limit", "map", "512MiB"])
                    .arg(&input)
                    .arg(&output);
            }
        }
        spatie_image_optimizer::run_command(
            &mut command,
            self.timeout,
            &spatie_image_optimizer::DummyLogger,
        )?;
        crate::conversion::read_encoded(output)
    }
}
