---
title: Requirements
weight: 5
---

- Use Rust 1.99+ and `laravel-rust = 0.1.0`. The crate uses edition 2024; building SQLite also requires a C compiler.
- Basic still-image operations use `spatie-image = 1.0.0` in process, with AVIF encoding enabled. The decoder applies EXIF orientation and limits each axis to 32,768 pixels, the image to 64 million pixels, and allocation to 256 MiB.
- Install ImageMagick 7's `magick` for advanced filters, animated images, TIFF/WebP/AVIF inputs and SVG generation.
- Install Poppler's `pdftoppm` for PDF thumbnails and FFmpeg for video frames.
- Install native optimizers separately for `spatie-image-optimizer = 1.0.2`. Sandbox external programs when handling untrusted input.
- Raster formats are JPEG, PNG, GIF, WebP, BMP, TIFF and AVIF. Animated output retains frames from GIF/WebP animations and multi-page TIFF; still output selects the first frame. Codec support depends on the installed native build.
- Serve the optional progressive renderer's browser module and stylesheet from your application. Image delivery still works without JavaScript.

## Older versions

- There is no release for Rust versions below 1.99. Use a supported toolchain to build the package.
