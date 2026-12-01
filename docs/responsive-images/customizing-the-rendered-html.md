---
title: Customizing the rendered HTML
weight: 3
---

- Use `img` to render `src`, `srcset` and `alt`, with optional extra attributes:

```rust
let html = library.img(&media, "thumb", &[("loading", "lazy"), ("class", "thumbnail")]).await?;
```

- The media name supplies alt text. Placeholder output includes a `data-media-progressive` wrapper and an aria-hidden placeholder image.
- Build custom markup with `get_url`, `srcset` and `media.placeholders`. Escape values in the application's template language. See [attribute restrictions](../storage-and-delivery.md#paths-urls-and-html).
