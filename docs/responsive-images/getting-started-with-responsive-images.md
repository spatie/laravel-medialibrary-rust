---
title: Getting started with responsive images
weight: 1
---

- Generate several image sizes so browsers can select an appropriate file for their layout and pixel density.
- Include a tiny blurred placeholder for progressive loading, or disable placeholders while keeping responsive files.
- Try the [demo](demo.md).

## Are you a visual learner?

- Watch [Responsive images](https://www.youtube.com/watch?v=-RPDEHV6Zlw).

### Introducing the srcset attribute

- A plain `src` uses the same file at every screen size:

```html
<img src="my-image.jpg" alt="A mountain">
```

- Add [`srcset`](https://html.spec.whatwg.org/multipage/embedded-content.html#attr-img-srcset) to describe available files and their widths:

```html
<img src="large.jpg" alt="A mountain"
     srcset="large.jpg 2400w, medium.jpg 1200w, small.jpg 600w">
```

### A pragmatic sizes approach

- Set `sizes` to describe the image's layout width at each breakpoint:

```html
<img src="large.jpg" alt="A mountain"
     srcset="large.jpg 2400w, medium.jpg 1200w, small.jpg 600w"
     sizes="(min-width: 1200px) 50vw, 100vw">
```

- The browser combines `srcset`, `sizes` and pixel density to choose a file. A 600-pixel layout width can use a 1200-pixel file on a 2× screen.
- Media Library starts with `sizes="100vw"`. Its browser module measures the rendered image and updates `sizes` to that width in viewport units. Resizing can load a larger file. Without JavaScript, the browser still loads the image.

<a id="progressive-image-loading"></a>

### Progressive image loading

- Responsive generation includes a tiny blurred placeholder by default. Its data URI appears in the initial HTML without another request.
- The provider embeds the stylesheet and browser module. Load them from a Laravel view using hash-versioned URLs:

```html
<link rel="stylesheet" href="{{ vendor_asset('media-library', 'responsive.css') }}">
<script type="module" src="{{ vendor_asset('media-library', 'responsive.js') }}"></script>
```

- Override either file in `public/vendor/media-library/` in your application. The module hides the placeholder after a successful image load and handles dynamically inserted images. No Node or Vite build is needed in the consuming application.
- Set `library.config.tiny_placeholders = false` to disable placeholders.

### Generating the necessary images

- Add `with_responsive_images()` when ingesting an image:

```rust
library.add_media(&your_model, &path_to_file)?
    .with_responsive_images()
    .to_media_collection("default", None).await?;
```

- Original variants are queued by default. Run the [worker](../advanced-usage/maintenance.md#run-the-durable-worker), then reload the media.
- Set `library.config.responsive_images_scheduling = Scheduling::Immediate` for after-commit execution. Deferred scheduling is rejected. Conversion variants follow their conversion's scheduling.
- Choose target widths with a [width calculator](using-your-own-width-calculator.md).

### Displaying responsive images

- Render the media with `img`:

```rust
let html = library.img(&media, "", &[("class", "photo")]).await?;
```

- Use `library.srcset(&media, "").await?` for a custom template's original variants.

### Generating responsive images for conversions

- Add `with_responsive_images()` to a [conversion](../converting-images/defining-conversions.md) for responsive derivatives:

```rust
use spatie_medialibrary::Conversion;

let greyscale = Conversion::new("my-conversion")
    .greyscale().quality(80).with_responsive_images();
```

- Pass `"my-conversion"` to async `img` or `srcset` to display those variants. Responsive files use JPEG defaults.
