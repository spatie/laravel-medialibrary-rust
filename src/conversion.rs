use crate::{Error, Result};
use image::{DynamicImage, ImageDecoder, ImageFormat};
use serde::{Deserialize, Serialize};
use spatie_image::{Image, ImageExt};
use std::io::Cursor;

pub(crate) mod crop;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Fit {
    Contain,
    Max,
    Fill,
    FillMax,
    Stretch,
    Crop,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum OutputFormat {
    Jpeg,
    Png,
    Webp,
    Gif,
    Avif,
    Tiff,
    Bmp,
}
impl OutputFormat {
    pub fn mime_type(self) -> &'static str {
        match self {
            Self::Jpeg => "image/jpeg",
            Self::Png => "image/png",
            Self::Webp => "image/webp",
            Self::Gif => "image/gif",
            Self::Avif => "image/avif",
            Self::Tiff => "image/tiff",
            Self::Bmp => "image/bmp",
        }
    }
    pub fn extension(self) -> &'static str {
        match self {
            Self::Jpeg => "jpg",
            Self::Png => "png",
            Self::Webp => "webp",
            Self::Gif => "gif",
            Self::Avif => "avif",
            Self::Tiff => "tiff",
            Self::Bmp => "bmp",
        }
    }
    fn image_format(self) -> ImageFormat {
        match self {
            Self::Jpeg => ImageFormat::Jpeg,
            Self::Png => ImageFormat::Png,
            Self::Webp => ImageFormat::WebP,
            Self::Gif => ImageFormat::Gif,
            Self::Avif => ImageFormat::Avif,
            Self::Tiff => ImageFormat::Tiff,
            Self::Bmp => ImageFormat::Bmp,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum Manipulation {
    ConstrainedResize {
        width: u32,
        height: u32,
        preserve_aspect_ratio: bool,
        do_not_upsize: bool,
    },
    Gamma(f32),
    Colorize {
        red: f32,
        green: f32,
        blue: f32,
    },
    Sepia,
    Pixelate(u32),
    SharpenAmount(f32),
    Background([u8; 4]),
    Canvas {
        width: i32,
        height: i32,
        position: Position,
        relative: bool,
        color: [u8; 4],
    },
    AlignedCrop {
        width: u32,
        height: u32,
        position: Position,
    },
    FocalCrop {
        width: u32,
        height: u32,
        x: u32,
        y: u32,
    },
    Border {
        width: u32,
        kind: Border,
        color: [u8; 4],
    },
    Insert(Overlay),
    Resize {
        width: u32,
        height: u32,
        fit: Fit,
    },
    Width(u32),
    Height(u32),
    Crop {
        x: u32,
        y: u32,
        width: u32,
        height: u32,
    },
    Rotate90,
    Rotate180,
    Rotate270,
    FlipHorizontal,
    FlipVertical,
    Grayscale,
    Blur(f32),
    Brightness(i32),
    Contrast(f32),
    Sharpen {
        sigma: f32,
        threshold: i32,
    },
    Watermark {
        bytes: Vec<u8>,
        x: i64,
        y: i64,
    },
}

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum Position {
    TopLeft,
    Top,
    TopRight,
    Left,
    #[default]
    Center,
    Right,
    BottomLeft,
    Bottom,
    BottomRight,
}
impl Position {
    pub(crate) fn gravity(self) -> &'static str {
        match self {
            Self::TopLeft => "NorthWest",
            Self::Top => "North",
            Self::TopRight => "NorthEast",
            Self::Left => "West",
            Self::Center => "Center",
            Self::Right => "East",
            Self::BottomLeft => "SouthWest",
            Self::Bottom => "South",
            Self::BottomRight => "SouthEast",
        }
    }
}
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Border {
    Expand,
    Overlay,
    Shrink,
}
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub enum Unit {
    #[default]
    Pixel,
    Percent,
}
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Overlay {
    pub bytes: Vec<u8>,
    pub position: Position,
    pub x: u32,
    pub y: u32,
    pub padding_unit: Unit,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub width_unit: Unit,
    pub height_unit: Unit,
    pub fit: Fit,
    pub alpha: u8,
}
impl Overlay {
    pub fn new(bytes: impl Into<Vec<u8>>) -> Self {
        Self {
            bytes: bytes.into(),
            position: Position::BottomRight,
            x: 0,
            y: 0,
            padding_unit: Unit::Pixel,
            width: None,
            height: None,
            width_unit: Unit::Pixel,
            height_unit: Unit::Pixel,
            fit: Fit::Contain,
            alpha: 100,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
pub enum Scheduling {
    Default,
    Immediate,
    Queued,
    Deferred,
}

/// An ordered image transformation. Setters consume and return the definition.
#[must_use]
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Conversion {
    pub name: String,
    pub manipulations: Vec<Manipulation>,
    pub format: OutputFormat,
    pub quality: u8,
    pub optimize: bool,
    pub scheduling: Scheduling,
    pub collections: Vec<String>,
    pub responsive: bool,
    pub keep_original_format: bool,
    pub pdf_page: u32,
    pub video_second: f64,
}

impl Conversion {
    pub fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            manipulations: Vec::new(),
            format: OutputFormat::Jpeg,
            quality: 85,
            optimize: true,
            scheduling: Scheduling::Default,
            collections: Vec::new(),
            responsive: false,
            keep_original_format: false,
            pdf_page: 1,
            video_second: 0.,
        }
    }
    pub fn manipulation(mut self, manipulation: Manipulation) -> Self {
        self.manipulations.push(manipulation);
        self
    }
    pub fn width(self, width: u32) -> Self {
        self.manipulation(Manipulation::Width(width))
    }
    pub fn height(self, height: u32) -> Self {
        self.manipulation(Manipulation::Height(height))
    }
    pub fn resize(
        self,
        width: u32,
        height: u32,
        preserve_aspect_ratio: bool,
        do_not_upsize: bool,
    ) -> Self {
        self.manipulation(Manipulation::ConstrainedResize {
            width,
            height,
            preserve_aspect_ratio,
            do_not_upsize,
        })
    }
    pub fn orientation(self, orientation: image::metadata::Orientation) -> Self {
        use image::metadata::Orientation;
        match orientation {
            Orientation::NoTransforms => self,
            Orientation::Rotate90 => self.manipulation(Manipulation::Rotate90),
            Orientation::Rotate180 => self.manipulation(Manipulation::Rotate180),
            Orientation::Rotate270 => self.manipulation(Manipulation::Rotate270),
            Orientation::FlipHorizontal => self.manipulation(Manipulation::FlipHorizontal),
            Orientation::FlipVertical => self.manipulation(Manipulation::FlipVertical),
            Orientation::Rotate90FlipH => self
                .manipulation(Manipulation::Rotate90)
                .manipulation(Manipulation::FlipHorizontal),
            Orientation::Rotate270FlipH => self
                .manipulation(Manipulation::Rotate270)
                .manipulation(Manipulation::FlipHorizontal),
        }
    }
    pub fn brightness(self, level: i32) -> Self {
        self.manipulation(Manipulation::Brightness(level))
    }
    pub fn contrast(self, level: f32) -> Self {
        self.manipulation(Manipulation::Contrast(level))
    }
    pub fn gamma(self, value: f32) -> Self {
        self.manipulation(Manipulation::Gamma(value))
    }
    pub fn colorize(self, red: f32, green: f32, blue: f32) -> Self {
        self.manipulation(Manipulation::Colorize { red, green, blue })
    }
    pub fn greyscale(self) -> Self {
        self.manipulation(Manipulation::Grayscale)
    }
    pub fn sepia(self) -> Self {
        self.manipulation(Manipulation::Sepia)
    }
    pub fn blur(self, amount: f32) -> Self {
        self.manipulation(Manipulation::Blur(amount))
    }
    pub fn sharpen(self, amount: f32) -> Self {
        self.manipulation(Manipulation::SharpenAmount(amount))
    }
    pub fn pixelate(self, size: u32) -> Self {
        self.manipulation(Manipulation::Pixelate(size))
    }
    pub fn background(self, color: [u8; 4]) -> Self {
        self.manipulation(Manipulation::Background(color))
    }
    pub fn crop(self, width: u32, height: u32, position: Position) -> Self {
        self.manipulation(Manipulation::AlignedCrop {
            width,
            height,
            position,
        })
    }
    pub fn manual_crop(self, width: u32, height: u32, x: u32, y: u32) -> Self {
        self.manipulation(Manipulation::Crop {
            x,
            y,
            width,
            height,
        })
    }
    pub fn focal_crop(self, width: u32, height: u32, x: u32, y: u32) -> Self {
        self.manipulation(Manipulation::FocalCrop {
            width,
            height,
            x,
            y,
        })
    }
    pub fn resize_canvas(
        self,
        width: i32,
        height: i32,
        position: Position,
        relative: bool,
        color: [u8; 4],
    ) -> Self {
        self.manipulation(Manipulation::Canvas {
            width,
            height,
            position,
            relative,
            color,
        })
    }
    pub fn border(self, width: u32, kind: Border, color: [u8; 4]) -> Self {
        self.manipulation(Manipulation::Border { width, kind, color })
    }
    pub fn watermark(self, overlay: Overlay) -> Self {
        self.manipulation(Manipulation::Insert(overlay))
    }
    pub fn fit(self, fit: Fit, width: u32, height: u32) -> Self {
        self.manipulation(Manipulation::Resize { width, height, fit })
    }
    pub fn format(mut self, format: OutputFormat) -> Self {
        self.format = format;
        self
    }
    pub fn quality(mut self, quality: u8) -> Self {
        self.quality = quality;
        self
    }
    pub fn non_optimized(mut self) -> Self {
        self.optimize = false;
        self
    }
    pub fn non_queued(mut self) -> Self {
        self.scheduling = Scheduling::Immediate;
        self
    }
    pub fn queued(mut self) -> Self {
        self.scheduling = Scheduling::Queued;
        self
    }
    pub fn deferred(mut self) -> Self {
        self.scheduling = Scheduling::Deferred;
        self
    }
    pub fn perform_on_collections(
        mut self,
        collections: impl IntoIterator<Item = impl Into<String>>,
    ) -> Self {
        self.collections = collections.into_iter().map(Into::into).collect();
        self
    }
    pub fn with_responsive_images(mut self) -> Self {
        self.responsive = true;
        self
    }
    pub fn keep_original_image_format(mut self) -> Self {
        self.keep_original_format = true;
        self
    }
    pub fn pdf_page(mut self, page: u32) -> Self {
        self.pdf_page = page;
        self
    }
    pub fn extract_video_frame_at_second(mut self, second: f64) -> Self {
        self.video_second = second;
        self
    }
    pub fn applies_to(&self, collection: &str) -> bool {
        self.collections.is_empty()
            || self
                .collections
                .iter()
                .any(|name| name == collection || name == "*")
    }
    pub(crate) fn validate(&self) -> Result<()> {
        crate::storage::validate_file_name(&self.name)?;
        if !(1..=100).contains(&self.quality)
            || self.pdf_page == 0
            || !self.video_second.is_finite()
            || self.video_second < 0.
        {
            return Err(Error::Invalid(
                "invalid conversion quality, page or timestamp".into(),
            ));
        }
        Ok(())
    }
}

/// Image engines own decoding limits and may support additional source formats.
pub trait ImageProcessor: Send + Sync {
    fn supports(&self, _mime: &str) -> bool {
        true
    }
    fn convert(&self, input: &[u8], mime: &str, conversion: &Conversion) -> Result<Vec<u8>>;
}

#[derive(Default)]
pub struct RasterProcessor;

impl ImageProcessor for RasterProcessor {
    fn supports(&self, mime: &str) -> bool {
        matches!(
            mime,
            "image/jpeg"
                | "image/png"
                | "image/gif"
                | "image/webp"
                | "image/bmp"
                | "image/tiff"
                | "image/avif"
        )
    }
    fn convert(&self, input: &[u8], mime: &str, conversion: &Conversion) -> Result<Vec<u8>> {
        conversion.validate()?;
        if matches!(
            mime,
            "image/gif" | "image/webp" | "image/tiff" | "image/avif"
        ) || conversion.manipulations.iter().any(|operation| {
            matches!(
                operation,
                Manipulation::Gamma(_)
                    | Manipulation::Colorize { .. }
                    | Manipulation::Sepia
                    | Manipulation::Pixelate(_)
                    | Manipulation::SharpenAmount(_)
                    | Manipulation::Background(_)
                    | Manipulation::Canvas { .. }
                    | Manipulation::AlignedCrop { .. }
                    | Manipulation::FocalCrop { .. }
                    | Manipulation::Border { .. }
                    | Manipulation::Insert(_)
                    | Manipulation::Brightness(_)
                    | Manipulation::Contrast(_)
                    | Manipulation::Blur(_)
            )
        }) {
            return crate::NativeProcessor::default().convert(input, mime, conversion);
        }
        let mut image = decode(input)?;
        for manipulation in &conversion.manipulations {
            image = apply(image, manipulation)?;
        }
        Ok(Image::from(image)
            .quality(conversion.quality)?
            .encode(conversion.format.image_format())?)
    }
}

pub(crate) fn dimensions(width: u32, height: u32) -> Result<()> {
    if width == 0
        || height == 0
        || width > 32_768
        || height > 32_768
        || u64::from(width) * u64::from(height) > 64_000_000
    {
        return Err(Error::Invalid(
            "image dimensions exceed limits or are zero".into(),
        ));
    }
    Ok(())
}

pub(crate) fn decode(input: &[u8]) -> Result<DynamicImage> {
    let mut reader = image::ImageReader::new(Cursor::new(input)).with_guessed_format()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(32_768);
    limits.max_image_height = Some(32_768);
    limits.max_alloc = Some(256 * 1024 * 1024);
    reader.limits(limits);
    let mut decoder = reader.into_decoder()?;
    let (width, height) = decoder.dimensions();
    dimensions(width, height)?;
    let orientation = decoder.orientation()?;
    let mut image = DynamicImage::from_decoder(decoder)?;
    image.apply_orientation(orientation);
    Ok(image)
}

pub(crate) fn read_encoded(path: impl AsRef<std::path::Path>) -> Result<Vec<u8>> {
    use std::io::Read;
    const MAXIMUM: u64 = 256 * 1024 * 1024;
    let mut bytes = Vec::new();
    std::fs::File::open(path)?
        .take(MAXIMUM + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAXIMUM {
        return Err(Error::TooBig {
            actual: bytes.len() as u64,
            maximum: MAXIMUM,
        });
    }
    Ok(bytes)
}

fn apply(image: DynamicImage, manipulation: &Manipulation) -> Result<DynamicImage> {
    Ok(match *manipulation {
        Manipulation::ConstrainedResize {
            width,
            height,
            preserve_aspect_ratio,
            do_not_upsize,
        } => {
            dimensions(width, height)?;
            let width = if do_not_upsize {
                width.min(image.width())
            } else {
                width
            };
            let height = if do_not_upsize {
                height.min(image.height())
            } else {
                height
            };
            if preserve_aspect_ratio {
                image.fit(
                    spatie_image::Fit::Contain,
                    width,
                    height,
                    image::Rgba([0; 4]),
                )?
            } else {
                image.fit(
                    spatie_image::Fit::Stretch,
                    width,
                    height,
                    image::Rgba([0; 4]),
                )?
            }
        }
        Manipulation::Resize { width, height, fit } => {
            dimensions(width, height)?;
            if fit == Fit::Crop {
                crop::resize(image, width, height)?
            } else if fit == Fit::Stretch {
                image.fit(
                    spatie_image::Fit::Stretch,
                    width,
                    height,
                    image::Rgba([0; 4]),
                )?
            } else {
                let (rw, rh) = fit_size(
                    image.width(),
                    image.height(),
                    width,
                    height,
                    matches!(fit, Fit::Max | Fit::Fill),
                );
                dimensions(rw, rh)?;
                let resized = image.fit(spatie_image::Fit::Stretch, rw, rh, image::Rgba([0; 4]))?;
                if matches!(fit, Fit::Fill | Fit::FillMax) {
                    center_canvas(resized, width, height)
                } else {
                    resized
                }
            }
        }
        Manipulation::Width(width) => {
            let height = ((u64::from(image.height()) * u64::from(width)
                + u64::from(image.width()) / 2)
                / u64::from(image.width()))
            .max(1);
            let height = u32::try_from(height)
                .map_err(|_| Error::Invalid("image dimensions overflow".into()))?;
            dimensions(width, height)?;
            image.fit(
                spatie_image::Fit::Stretch,
                width,
                height,
                image::Rgba([0; 4]),
            )?
        }
        Manipulation::Height(height) => {
            let width = ((u64::from(image.width()) * u64::from(height)
                + u64::from(image.height()) / 2)
                / u64::from(image.height()))
            .max(1);
            let width = u32::try_from(width)
                .map_err(|_| Error::Invalid("image dimensions overflow".into()))?;
            dimensions(width, height)?;
            image.fit(
                spatie_image::Fit::Stretch,
                width,
                height,
                image::Rgba([0; 4]),
            )?
        }
        Manipulation::Crop {
            x,
            y,
            width,
            height,
        } => {
            dimensions(width, height)?;
            if u64::from(x) + u64::from(width) > u64::from(image.width())
                || u64::from(y) + u64::from(height) > u64::from(image.height())
            {
                return Err(Error::Invalid("crop is outside image".into()));
            }
            image.crop_imm(x, y, width, height)
        }
        Manipulation::Rotate90 => image.rotate90(),
        Manipulation::Rotate180 => image.rotate180(),
        Manipulation::Rotate270 => image.rotate270(),
        Manipulation::FlipHorizontal => image.fliph(),
        Manipulation::FlipVertical => image.flipv(),
        Manipulation::Grayscale => image.grayscale(),
        Manipulation::Blur(sigma) => {
            if !sigma.is_finite() || !(0. ..=100.).contains(&sigma) {
                return Err(Error::Invalid("blur must be between 0 and 100".into()));
            }
            image.blur(sigma)
        }
        Manipulation::Brightness(value) => {
            if !(-255..=255).contains(&value) {
                return Err(Error::Invalid(
                    "brightness must be between -255 and 255".into(),
                ));
            }
            image.brighten(value)
        }
        Manipulation::Contrast(value) => {
            if !value.is_finite() {
                return Err(Error::Invalid("contrast must be finite".into()));
            }
            image.adjust_contrast(value)
        }
        Manipulation::Sharpen { sigma, threshold } => {
            if !sigma.is_finite() || !(0. ..=100.).contains(&sigma) {
                return Err(Error::Invalid(
                    "sharpen sigma must be between 0 and 100".into(),
                ));
            }
            image.unsharpen(sigma, threshold)
        }
        Manipulation::Watermark { ref bytes, x, y } => {
            let mut image = image;
            let watermark = decode(bytes)?;
            image::imageops::overlay(&mut image, &watermark, x, y);
            image
        }
        _ => {
            return Err(Error::Invalid(
                "operation requires the native image processor".into(),
            ));
        }
    })
}

fn center_canvas(image: DynamicImage, width: u32, height: u32) -> DynamicImage {
    let mut canvas = DynamicImage::new_rgba8(width, height);
    let x = i64::from(width / 2) - i64::from(image.width() / 2);
    let y = i64::from(height / 2) - i64::from(image.height() / 2);
    image::imageops::overlay(&mut canvas, &image, x, y);
    canvas
}

// Size::resize considers both sequential axis orders. Rounding only the final ratio
// changes dimensions (for example, 340x280 contained in 60x100 is 60x50, not 60x49).
fn fit_size(sw: u32, sh: u32, width: u32, height: u32, no_upsize: bool) -> (u32, u32) {
    fn axis(w: u32, h: u32, desired: u32, no_upsize: bool) -> (u32, u32) {
        let next = if no_upsize { desired.min(w) } else { desired };
        let other = (f64::from(next) / (f64::from(w) / f64::from(h)))
            .round()
            .max(1.) as u32;
        (next, if no_upsize { other.min(h) } else { other })
    }
    let (w, h) = axis(sw, sh, width, no_upsize);
    let (h, w) = axis(h, w, height, no_upsize);
    if w <= width && h <= height {
        return (w, h);
    }
    let (h, w) = axis(sh, sw, height, no_upsize);
    axis(w, h, width, no_upsize)
}

/// Default PHP-compatible width calculation: approximately 30% fewer bytes per step.
pub trait WidthCalculator: Send + Sync {
    fn widths(&self, file_size: u64, width: u32, height: u32) -> Vec<u32>;
}
pub struct FileSizeOptimizedWidthCalculator;
impl WidthCalculator for FileSizeOptimizedWidthCalculator {
    fn widths(&self, file_size: u64, width: u32, _height: u32) -> Vec<u32> {
        let mut widths = vec![width];
        let mut ratio: f64 = 0.7;
        while file_size as f64 * ratio >= 10_240. {
            let next = (f64::from(width) * ratio.sqrt()).floor() as u32;
            if next < 20 {
                break;
            }
            if widths.last() != Some(&next) {
                widths.push(next);
            }
            ratio *= 0.7;
        }
        widths
    }
}

pub trait TinyPlaceholderGenerator: Send + Sync {
    fn generate(&self, bytes: &[u8]) -> Result<String>;
}
pub struct BlurredPlaceholder;
impl TinyPlaceholderGenerator for BlurredPlaceholder {
    fn generate(&self, bytes: &[u8]) -> Result<String> {
        use base64::Engine;
        let image = decode(bytes)?.thumbnail(32, 32).blur(2.);
        let output = Image::from(image).quality(30)?.encode(ImageFormat::Jpeg)?;
        Ok(format!(
            "data:image/jpeg;base64,{}",
            base64::engine::general_purpose::STANDARD.encode(output)
        ))
    }
}
