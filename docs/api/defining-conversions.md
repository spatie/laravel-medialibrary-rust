---
title: Defining conversions
weight: 2
---

- Return definitions from `HasMedia::media_conversions`. Start with `Conversion::new` and chain consuming setters.
- See [defining conversions](../converting-images/defining-conversions.md) for examples.

## General methods

### Conversion::new

- `Conversion::new("thumb")` creates a conversion definition.

### perform_on_collections

- `conversion.perform_on_collections(["images", "downloads"])` limits it to those collections. Without this setting, it runs on every collection.

### queued

- `conversion.queued()` explicitly schedules it for a worker, even when `queue_conversions_by_default = false`. Definitions without an explicit scheduling choice inherit that library setting, which defaults to `true`.

### non_queued

- `conversion.non_queued()` runs it after transaction commit. Deferred definitions are unsupported and return an error; use queued work for background processing.

### Image loading attributes

- Pass `loading` when rendering: `library.img(&media, "thumb", &[("loading", "lazy")]).await?`. Use `eager` for eager loading, or omit it to leave the choice to the browser.
- Read more about [native lazy loading](https://css-tricks.com/native-lazy-loading/).

## Image manipulations

- Chain image operations on the conversion:

```rust
use spatie_medialibrary::{Conversion, Fit, OutputFormat};

let thumb = Conversion::new("thumb")
    .fit(Fit::Crop, 368, 232)
    .greyscale()
    .format(OutputFormat::Webp)
    .quality(80);
```

- Use typed `Manipulation` values for operations that need more options. Run `cargo doc --open` for the complete operation and argument list.
