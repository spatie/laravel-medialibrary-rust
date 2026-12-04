---
title: Customizing the rendered HTML
weight: 3
---

Media Library renders an `<img>` tag with `src`, `srcset` and `alt` attributes through `img`. You can pass extra attributes as name and value pairs:

```rust
let html = library.img(&media, "thumb", &[("loading", "lazy"), ("class", "thumbnail")]).await?;
```

Attribute values are escaped for you. Names may only contain letters, digits, dashes and underscores. Event handlers such as `onload` and the reserved `src`, `srcset`, `alt`, `sizes` and `style` attributes are rejected with an `Error::Invalid`.

The media's name becomes the alt text. When the media has a placeholder, the output is wrapped in a `data-media-progressive` element together with an `aria-hidden` placeholder image.

There are no templates to publish. If you need different markup, build it yourself with `get_url`, `srcset` and `media.placeholders`, and escape the values in your application's template language. See the [attribute restrictions](../storage-and-delivery.md#paths-urls-and-html) for which extra attributes `img` accepts.
