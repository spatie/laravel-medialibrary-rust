---
title: Generating your own tiny placeholder
weight: 4
---

When generating responsive images, Media Library creates a tiny blurred version of your image for [progressive image loading](getting-started-with-responsive-images.md#progressive-image-loading).

If you'd rather generate a different placeholder, implement `TinyPlaceholderGenerator` and register it with `library.placeholder_generator(...)`.

The trait has a single method, `generate(&[u8]) -> Result<String>`. It receives the source image bytes and returns a data URI. `img` renders base64 JPEG, PNG and WebP data URIs, and returns an error for anything else. With `use_php_media_model`, it also accepts base64 SVG data URIs, and Media Library wraps your placeholder in an SVG to match the PHP package.

The default `BlurredPlaceholder` produces a blurred JPEG no larger than 32 × 32 pixels.
