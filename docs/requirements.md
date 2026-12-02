---
title: Requirements
weight: 5
---

- Use Rust 1.99+ and `laravel-rust` 0.1.4 or a compatible later patch. The crate uses edition 2024; building SQLite also requires a C compiler.
- Basic still-image operations use `spatie-image = 0.1.0` in process, with AVIF encoding enabled. The decoder applies EXIF orientation and limits each axis to 32,768 pixels, the image to 64 million pixels, and allocation to 256 MiB.
- Install ImageMagick 7's `magick` for advanced filters, animated images, TIFF/WebP/AVIF inputs and SVG generation.
- Install Poppler's `pdftoppm` for PDF thumbnails and FFmpeg for video frames.
- Install native optimizers separately for `spatie-image-optimizer = 0.1.0`. Sandbox external programs when handling untrusted input.
- Raster formats are JPEG, PNG, GIF, WebP, BMP, TIFF and AVIF. Animated output retains frames from GIF/WebP animations and multi-page TIFF; still output selects the first frame. Codec support depends on the installed native build.
- Load the optional progressive renderer's embedded browser module and stylesheet from `/vendor/media-library/` using Laravel's `vendor_asset` helper. Image delivery still works without JavaScript.

## Older versions

- There is no release for Rust versions below 1.99. Use a supported toolchain to build the package.
