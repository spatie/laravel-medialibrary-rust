---
title: Using image generators
weight: 1
---

Media Library converts standard images out of the box. For other file types like PDFs, SVGs and videos, it uses image generators to create a base image first, then runs your normal conversion on it.

Unlike the PHP package, generators are opt-in. You register the ones you need on a processor:

```rust
use spatie_medialibrary::{GeneratingProcessor, GeneratorKind, NativeImageGenerator};

let processor = GeneratingProcessor::new()
    .with_generator(NativeImageGenerator::new(GeneratorKind::Pdf))
    .with_generator(NativeImageGenerator::new(GeneratorKind::Svg))
    .with_generator(NativeImageGenerator::new(GeneratorKind::Video));
```

Then pass the processor to `library.image_processor(processor)`.

Each native generator runs an external program. Arguments are passed directly, never through a shell, and every run has a 60 second deadline. You can change the program and the deadline through the generator's `binary` and `timeout` fields. If you accept untrusted uploads, install and sandbox these programs carefully.

## PDF

The PDF generator requires Poppler's `pdftoppm`.

By default, Media Library generates the preview from the first page. Use `pdf_page` on your conversion to pick a different page. Page numbers start at one:

```rust
use spatie_medialibrary::Conversion;

let thumb = Conversion::new("thumb").width(368).height(232).pdf_page(2);
```

## SVG

Converting SVG files requires ImageMagick 7. `NativeImageGenerator::new(GeneratorKind::Svg)` uses `magick` to render them.

## Video

The video generator requires [FFmpeg](https://ffmpeg.org/download.html).

Use `extract_video_frame_at_second` to pick which timestamp to capture. It defaults to `0.` and accepts fractions of a second:

```rust
use spatie_medialibrary::Conversion;

let thumb = Conversion::new("thumb")
    .width(368).height(232)
    .extract_video_frame_at_second(20.)
    .perform_on_collections(["videos"]);
```

Once generated, you can use the thumbnail as a video's poster. Call `get_url(&media, "thumb").await?` for the poster and `get_url(&media, "").await?` for the video source.
