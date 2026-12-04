---
title: Requirements
weight: 5
---

Media Library requires **Rust 1.99+** and `laravel-rust >=0.1.0, <1.0`. The crate uses edition 2024. If you build with SQLite, you also need a C compiler.

Basic still-image operations run in process through `spatie-image = 0.1.0`, with AVIF encoding enabled. The decoder applies EXIF orientation. It limits each axis to 32,768 pixels, the whole image to 64 million pixels, and allocation to 256 MiB.

Extra native tools are needed for some formats:

- **Advanced filters, animated images, TIFF, WebP and AVIF inputs, and SVG generation**: ImageMagick 7's `magick`
- **PDF thumbnails**: Poppler's `pdftoppm`
- **Video frames**: FFmpeg

Converted images are optimized with `spatie-image-optimizer = 1.0.1`. Install the native optimizers it calls separately. When you handle untrusted input, run these external programs in a sandbox.

The supported raster formats are JPEG, PNG, GIF, WebP, BMP, TIFF and AVIF. Animated output keeps the frames of GIF and WebP animations and multi-page TIFF files. Still output uses the first frame. Which codecs work depends on your installed native build.

The optional progressive renderer comes with an embedded browser module and stylesheet. Load them from `/vendor/media-library/` using Laravel's `vendor_asset` helper. Image delivery still works without JavaScript.

## Older versions

There is no release for Rust versions below 1.99. Use a supported toolchain to build the package.
