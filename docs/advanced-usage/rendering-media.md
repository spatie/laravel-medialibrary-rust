---
title: Rendering media
weight: 5
---

- Render an image in a view with `img`:

```rust
let html = library.img(&media, "", &[]).await?;
```

- The resulting `img` tag points to the media URL. Pass a conversion name to render a derivative:

```rust
let html = library.img(&media, "thumb", &[]).await?;
```

- Add extra attributes with the final argument:

```rust
let html = library.img(&media, "", &[("class", "my-class"), ("loading", "lazy")]).await?;
```

- Build conditional class names before passing them. Use CSS classes rather than inline styles.

## Customizing the views

- Combine `get_url`, `srcset` and `media.placeholders` in a custom template. See [customizing the rendered HTML](../responsive-images/customizing-the-rendered-html.md).
