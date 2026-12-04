---
title: Rendering media
weight: 5
---

When a media item represents an image, you can render it in a view with `img`:

```rust
let html = library.img(&media, "", &[]).await?;
```

This returns an `<img>` tag pointing to the media's URL, with the media name as its `alt` text.

To render a specific conversion, pass its name as the second argument:

```rust
let html = library.img(&media, "thumb", &[]).await?;
```

## Adding HTML attributes

Pass extra HTML attributes as the final argument:

```rust
let html = library.img(&media, "", &[("class", "my-class"), ("loading", "lazy")]).await?;
```

Attribute values are escaped. There are no conditional class arrays, so build conditional class names before you pass them. Use CSS classes rather than inline styles. `img` returns `Error::Invalid` if you pass `style`, an event handler attribute starting with `on`, or one of the attributes it sets itself (`src`, `srcset`, `alt` and `sizes`).

## Lazy loading

There is no separate `lazy` method. Pass `("loading", "lazy")` as an attribute, as in the example above.

## Customizing the views

There are no views to publish. To take full control of the markup, combine `get_url`, `srcset` and `media.placeholders` in your own template. See [customizing the rendered HTML](../responsive-images/customizing-the-rendered-html.md).
