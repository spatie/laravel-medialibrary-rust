---
title: Using image generators
weight: 1
---

- Register image generators to create previews of PDFs, SVGs and videos before applying ordinary conversion operations:

```rust
use spatie_medialibrary::{GeneratingProcessor, GeneratorKind, NativeImageGenerator};

let processor = GeneratingProcessor::new()
    .with_generator(NativeImageGenerator::new(GeneratorKind::Pdf))
    .with_generator(NativeImageGenerator::new(GeneratorKind::Svg))
    .with_generator(NativeImageGenerator::new(GeneratorKind::Video));
```

- Pass the processor to `library.image_processor(processor)`.

## PDF

- Install Poppler's `pdftoppm`.
- Choose a page with `pdf_page`; numbering starts at one and defaults to the first page:

```rust
use spatie_medialibrary::Conversion;

let thumb = Conversion::new("thumb").width(368).height(232).pdf_page(2);
```

## SVG

- Install ImageMagick 7. `NativeImageGenerator::new(GeneratorKind::Svg)` uses `magick` to render SVGs.

## Video

- Install [FFmpeg](https://ffmpeg.org/download.html).
- Choose the frame time with `extract_video_frame_at_second`:

```rust
use spatie_medialibrary::Conversion;

let thumb = Conversion::new("thumb")
    .width(368).height(232)
    .extract_video_frame_at_second(20.)
    .perform_on_collections(["videos"]);
```

- Use `get_url(&media, "thumb").await?` for a video's poster and `get_url(&media, "").await?` for its source.
