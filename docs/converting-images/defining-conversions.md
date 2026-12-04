---
title: Defining conversions
weight: 1
---

When you add files to Media Library, it can automatically create derived versions such as thumbnails and banners.

## A single conversion

You can return `Conversion` definitions from your [model's HasMedia implementation](../basic-usage/preparing-your-model.md), or register them directly on the library. Here's a conversion registered directly, followed by an upload that uses it:

```rust
library.register_conversion(&your_model.kind,
    Conversion::new("preview").width(48).non_queued().non_optimized());
let media = library.add_media(&your_model, &path_to_file)?
    .to_media_collection("photos", None).await?;
let url = library.get_url(&media, "preview").await?;
assert!(media.has_generated_conversion("preview"));
```

Alongside the original file, Media Library created the `preview` conversion, 48 pixels wide. Because the conversion is non-queued, it is ready as soon as the upload finishes, and `get_url` returns its URL.

Conversions are saved as JPEG and run on the queue by default. You can chain `format`, `quality`, `fit`, `crop` and other manipulations to change the output. Each setter consumes the definition and returns it, so you can keep chaining. To keep the source image's format instead of converting to JPEG, chain `keep_original_image_format()`.

By default, a conversion runs on files in every collection. To restrict it to specific collections, use `perform_on_collections`:

```rust
let thumb = Conversion::new("thumb")
    .perform_on_collections(["photos"])
    .width(160)
    .format(OutputFormat::Webp)
    .quality(80);
```

Some advanced operations and all non-raster generators need [native tools](../requirements.md), so install those first if you use them.

## Image engine

The default raster processor uses `spatie-image = 0.1.0` for resizing and encoding still images. Manipulations run in the order you define them, after decoding limits and EXIF orientation are applied.

You can choose one of these fits:

- `Contain` preserves the aspect ratio and allows upscaling within the requested bounds.
- `Max` preserves the aspect ratio without upscaling or adding a canvas.
- `Fill` centers the contained image on an exact-size transparent canvas without upscaling.
- `FillMax` centers the contained image on an exact-size transparent canvas, and allows upscaling.
- `Crop` scales the image to cover the rectangle, then crops the center. It never stretches the subject.
- `Stretch` resizes to the exact dimensions without preserving the aspect ratio.

When a full cover resize for an extreme-aspect-ratio crop would exceed the image limits, Media Library samples only the visible viewport. Input and output limits still apply. Temporary previews also accept images that are one pixel wide or one pixel high.

Contained dimensions are calculated one axis at a time, with rounding. The raster and native processors both follow this rule, including for narrow images and at rounding boundaries.

To choose a canvas color, follow a fit with `background([r, g, b, a])`. This uses the native processor. The `crop` and `manual_crop` methods cut pixels without a cover resize.

If you have existing `Crop` and `Max` conversions, regenerate them to apply their corrected geometry. Use `Stretch` if you want the former `Crop` behavior, or `FillMax` for the former `Max` behavior. Exhaustive matches on `Fit` must include `FillMax`.

Quality must be between 1 and 100. In-process JPEG output flattens transparency onto white, and this includes tiny placeholders. For PNG, quality controls the lossless compression effort. WebP encoding is lossless. AVIF encoding is enabled, but decoding AVIF needs the native processor.

ImageMagick handles advanced filters, canvases, borders, positioned overlays, pixel-based focal crops, and GIF, WebP, TIFF and AVIF inputs. Animated output keeps its frames, delays and loop counts.

Native generators rasterize PDF, SVG and video sources before the conversion runs. Optimization runs separately, after encoding, through `spatie-image-optimizer`.

## Queuing conversions

New definitions follow `queue_conversions_by_default`, which starts out as `true`. Chaining `queued()` sends a conversion to the queue regardless of that default.

Run a worker with `queue:work --queue=media` to process queued conversions. Each job carries the resolved definition. Dispatch waits for the surrounding transaction to commit and is discarded on rollback, but it does have the [native crash window](../storage-and-delivery.md#transactions-and-retries).

If you want a conversion to run without the queue, chain `non_queued()`. It runs after the surrounding transaction commits. Setting `queue_conversions_by_default = false` only affects definitions that don't make an explicit scheduling choice.

Reload the media after an outer transaction or a worker finishes to see the generated conversions. The queue connection and name come from your [configuration](../installation-setup.md). [Custom jobs](../advanced-usage/maintenance.md#custom-jobs) may select their own queue.

## Deferred conversions

Unlike the PHP package, Media Library rejects `deferred()`. Use native queued work for background processing instead.

## Using model properties in a conversion

Model-aware definitions receive `Some(&Media)`, so they can inspect custom properties. Register current owner snapshots in your ingestion and maintenance processes.

Collections can also define their own conversions and select a disk for their derivatives.
