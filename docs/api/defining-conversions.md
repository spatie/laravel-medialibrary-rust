---
title: Defining conversions
weight: 2
---

Define conversions by returning them from `HasMedia::media_conversions`. Start each one with `Conversion::new` and chain any of the methods below. Every setter consumes the definition and returns it.

See [defining conversions](../converting-images/defining-conversions.md) for full usage examples.

## General methods

### Conversion::new

`Conversion::new("thumb")` creates a new conversion definition named `thumb`.

### perform_on_collections

`conversion.perform_on_collections(["images", "downloads"])` limits the conversion to those collections. Without this setting, it runs on every collection.

### queued

`conversion.queued()` schedules the conversion on a worker, even when `queue_conversions_by_default` is `false`. A definition without an explicit scheduling choice follows that library setting, which defaults to `true`.

### non_queued

`conversion.non_queued()` runs the conversion right after the transaction commits.

### deferred

`deferred()` exists, but deferred scheduling is not supported. Adding media with a deferred conversion returns an error. Use queued work for background processing.

### keep_original_image_format

`keep_original_image_format()` keeps the source image's format instead of converting the output to JPEG.

### non_optimized

`non_optimized()` skips the image optimizers for this conversion.

### with_responsive_images

`with_responsive_images()` generates responsive variants for this conversion.

### pdf_page

`pdf_page(page)` chooses which page of a PDF to render when generating a thumbnail. Pages start at 1, which is also the default.

### extract_video_frame_at_second

`extract_video_frame_at_second(second)` chooses the timestamp, in seconds, to capture when generating a video thumbnail.

### Image loading attributes

Unlike the PHP package, a conversion does not store a `loading` value. You pass it when you render the image instead: `library.img(&media, "thumb", &[("loading", "lazy")]).await?`. Use `eager` for eager loading, or leave it out to let the browser decide.

You can read more about [native lazy loading](https://css-tricks.com/native-lazy-loading/).

## Image manipulations

You can chain image operations on the conversion:

```rust
use spatie_medialibrary::{Conversion, Fit, OutputFormat};

let thumb = Conversion::new("thumb")
    .fit(Fit::Crop, 368, 232)
    .greyscale()
    .format(OutputFormat::Webp)
    .quality(80);
```

For operations that need more options, use typed `Manipulation` values. Run `cargo doc --open` to see every operation and its arguments.
