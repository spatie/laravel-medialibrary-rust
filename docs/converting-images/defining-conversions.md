---
title: Defining conversions
weight: 1
---

- Return `Conversion` definitions from a [model's HasMedia implementation](../basic-usage/preparing-your-model.md), or register them directly:

```rust
library.register_conversion(&your_model.kind,
    Conversion::new("preview").width(48).non_queued().non_optimized());
let media = library.add_media(&your_model, &path_to_file)?
    .to_media_collection("photos", None).await?;
let url = library.get_url(&media, "preview").await?;
assert!(media.has_generated_conversion("preview"));
```

- Conversions default to JPEG and queued execution. Chain `format`, `quality`, `fit`, `crop` and other manipulations to change the output. Setters consume and return the definition.
- Install [native tools](../requirements.md) for advanced operations and non-raster generators:

```rust
let thumb = Conversion::new("thumb")
    .perform_on_collections(["photos"])
    .width(160)
    .format(OutputFormat::Webp)
    .quality(80);
```

## Image engine

- The default raster processor uses `spatie-image = 1.0.0` for still-image resizing and encoding. Manipulations run in definition order, after decoding limits and EXIF orientation.

- `Contain` preserves aspect ratio and allows upscaling within the requested bounds.
- `Max` preserves aspect ratio without upscaling or adding a canvas.
- `Fill` centers the contained image on an exact-size transparent canvas without upscaling.
- `FillMax` centers the contained image on an exact-size transparent canvas, allowing upscaling.
- `Crop` scales to cover the rectangle, then crops the center; it never stretches the subject.
- Extreme-aspect-ratio crops sample only the visible viewport when a full cover resize would exceed image limits. Input and output limits still apply; temporary previews also accept one-pixel-wide or one-pixel-high images.
- `Stretch` resizes to the exact dimensions without preserving aspect ratio.
- Contained dimensions use sequential, rounded axis calculations. Both the raster and native processors use this rule, including narrow images and rounding boundaries.
- Follow a fit with `background([r, g, b, a])` to choose a canvas color. This uses the native processor. `crop` and `manual_crop` cut pixels without a cover resize.
- Regenerate existing `Crop` and `Max` conversions to apply their corrected geometry. Use `Stretch` for the former `Crop` behavior, or `FillMax` for the former `Max` behavior. Exhaustive `Fit` matches must include `FillMax`.

- Quality must be 1 through 100. In-process JPEG output flattens transparency onto white, including tiny placeholders. PNG quality controls lossless compression effort; WebP encoding is lossless. AVIF encoding is enabled; AVIF decoding needs the native processor.
- ImageMagick handles advanced filters, canvas/border/positioned overlays, pixel-based focal crops, and GIF/WebP/TIFF/AVIF inputs. Animated output retains frames, delays and loop counts.
- Native generators rasterize PDF/SVG/video sources before conversion. Optimization runs separately after encoding through `spatie-image-optimizer`.

## Scheduling

- New definitions inherit `queue_conversions_by_default`, initially `true`. `queued()` explicitly selects the queue regardless of that default.
- Run `queue:work --queue=media`. Jobs carry the resolved definition. Dispatch waits for commit and is discarded on rollback, but has the [native crash window](../storage-and-delivery.md#transactions-and-retries).
- `non_queued()` runs after the surrounding transaction commits. Setting `queue_conversions_by_default = false` affects only definitions without an explicit scheduling choice.
- Reload media after an outer transaction or worker finishes. Queue connection and name come from [configuration](../installation-setup.md); [custom jobs](../advanced-usage/maintenance.md#custom-jobs) may select their own queue.
- `deferred()` is rejected. Use native queued work for background processing.
- Model-aware definitions receive `Some(&Media)` and can inspect custom properties. Register current owner snapshots in ingestion and maintenance processes. Collections may also define conversions and select a derivative disk.
