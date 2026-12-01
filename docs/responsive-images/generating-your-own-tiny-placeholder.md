---
title: Generating your own tiny placeholder
weight: 4
---

- Responsive generation includes a tiny blurred image for [progressive loading](getting-started-with-responsive-images.md#progressive-image-loading).
- Implement `TinyPlaceholderGenerator` and register it with `library.placeholder_generator(...)` to change the placeholder.
- Its `generate(&[u8]) -> Result<String>` method takes source bytes and returns a data URI. The default `BlurredPlaceholder` produces a blurred image no larger than 32 × 32 pixels.
