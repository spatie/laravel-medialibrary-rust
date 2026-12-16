---
title: Getting started with responsive images
weight: 1
---

Websites are viewed on all kinds of screens and connections. Sending the same huge image everywhere wastes bandwidth on mobile devices, while sending a tiny image looks blurry on desktop.

Media Library can generate several sizes of an image, so browsers can pick the right file for their layout and pixel density. It also includes a tiny blurred placeholder for progressive loading. You can disable the placeholder and still keep the responsive files.

[Try a demo of the concept here.](demo.md)

### Introducing the srcset attribute

Normally you render an image with a single `src` attribute:

```html
<img src="my-image.jpg" alt="A mountain">
```

With this markup, every browser downloads `my-image.jpg` regardless of screen size.

As defined in the [HTML specification](https://html.spec.whatwg.org/multipage/embedded-content.html#attr-img-srcset), you can add a `srcset` attribute to list multiple versions of the image alongside their widths:

```html
<img src="large.jpg" alt="A mountain"
     srcset="large.jpg 2400w, medium.jpg 1200w, small.jpg 600w">
```

### A pragmatic sizes approach

`srcset` is usually paired with `sizes`, so the browser knows ahead of time how wide the image will appear at each breakpoint:

```html
<img src="large.jpg" alt="A mountain"
     srcset="large.jpg 2400w, medium.jpg 1200w, small.jpg 600w"
     sizes="(min-width: 1200px) 50vw, 100vw">
```

With both attributes set, the browser combines `srcset`, `sizes` and the screen's pixel density to pick a file on its own. If the image is 600 pixels wide in the layout, a 2x screen can use the 1200 pixel file so the image stays sharp.

Media Library renders `sizes="100vw"` initially. Its browser module then measures the rendered image and sets `sizes` to that width in CSS pixels. If the user resizes the page, the module updates `sizes` again, and the browser may load a larger file. Without JavaScript, the browser still loads the image.

<a id="progressive-image-loading"></a>

### Progressive image loading

On slower connections, you've probably seen sites show a soft, blurred preview of an image before the full version finishes downloading. That preview is a tiny image scaled up, so the user gets an instant hint of the image.

Responsive generation includes a tiny blurred placeholder by default. Its data URI is part of the initial HTML, so it doesn't need another request.

The service provider embeds a stylesheet and a browser module for this. Load them from a Laravel view using hash-versioned URLs:

```html
<link rel="stylesheet" href="{{ vendor_asset('media-library', 'responsive.css') }}">
<script type="module" src="{{ vendor_asset('media-library', 'responsive.js') }}"></script>
```

You can override either file by placing your own version in `public/vendor/media-library/` in your application. The module hides the placeholder once the image loads successfully, and it also handles images that are inserted dynamically. Your application doesn't need a Node or Vite build for this.

If you want responsive images without the placeholder, set `library.config.tiny_placeholders = false`. The browser module only works on images with a placeholder, so `sizes` then stays at `100vw`.

### Generating the necessary images

Chain `with_responsive_images()` when adding an image:

```rust
library.add_media(&your_model, &path_to_file)?
    .with_responsive_images()
    .to_media_collection("default", None).await?;
```

Responsive variants of the original are queued by default. Run the [worker](../advanced-usage/maintenance.md#run-the-durable-worker), then reload the media.

If you'd rather generate them right after the transaction commits, set `library.config.responsive_images_scheduling = Scheduling::Immediate`. Deferred scheduling is rejected. Variants of a conversion follow that conversion's scheduling.

See [using your own width calculator](using-your-own-width-calculator.md) to learn how the target widths are chosen and how to customize them.

### Displaying responsive images

Render the media with `img`:

```rust
let html = library.img(&media, "", &[("class", "photo")]).await?;
```

The empty conversion name selects the original's variants. If you write your own template, call `library.srcset(&media, "").await?` to get the `srcset` value for them.

### Generating responsive images for conversions

You can also generate responsive images for any [image conversion](../converting-images/defining-conversions.md) by chaining `with_responsive_images()` on the conversion definition.

Here's an example that creates a greyscale conversion along with responsive variations:

```rust
use spatie_medialibrary::Conversion;

let greyscale = Conversion::new("my-conversion")
    .greyscale().quality(80).with_responsive_images();
```

To display those variants, pass `"my-conversion"` to `img` or `srcset`. Both are async. The variants are resized from the converted image and encoded as JPEG at the default quality. With `use_php_media_model`, they keep the converted image's format instead. Unlike the PHP package, the conversion's `quality` doesn't apply to them.

### Responsive images on a private disk

The `srcset` rendered above uses public URLs. If your media lives on a private disk, such as a private S3 bucket, those URLs won't load. Use `get_temporary_srcset` instead, which signs every responsive image URL:

```rust
let expires_at = laravel::now().timestamp().as_second() as u64 + 5 * 60;
let src = library.get_temporary_url(&media, "", expires_at).await?;
let srcset = library.get_temporary_srcset(&media, "", None, &[]).await?;
```

Use these values in your template's `src` and `srcset` attributes, with `sizes="(max-width: 800px) 100vw, 800px"` and the media's name as `alt`. Escape attribute values in your template language. `img` still renders public URLs.

For a conversion, pass its name:

```rust
let expires_at = laravel::now().timestamp().as_second() as u64 + 5 * 60;
let src = library.get_temporary_url(&media, "thumb", expires_at).await?;
let srcset = library.get_temporary_srcset(&media, "thumb", None, &[]).await?;
```

Both responsive-image methods accept an expiration as a Unix timestamp in seconds and signing options as name and value pairs. When you pass `None` for the expiration, `library.config.temporary_url_default_lifetime` is used. It defaults to five minutes and can also be set with `MEDIA_TEMPORARY_URL_DEFAULT_LIFETIME`:

```rust
let expires_at = laravel::now().timestamp().as_second() as u64 + 30 * 60;
let srcset = library.get_temporary_srcset(&media, "thumb", Some(expires_at), &[]).await?;
```

If you only need the signed URLs, use `get_responsive_image_temporary_urls`:

```rust
let expires_at = laravel::now().timestamp().as_second() as u64 + 30 * 60;
let urls = library.get_responsive_image_temporary_urls(&media, "thumb", Some(expires_at), &[]).await?;
```

The URLs are signed on the disk the responsive images are stored on, so this also works when [conversions are stored on a separate disk](../advanced-usage/working-with-multiple-filesystems.md). The disk has to support temporary URLs, like S3 or a local disk with a mount. Each URL uses the file's saved storage path, even if you have since changed your path generator. A conversion without responsive images returns an empty list or an empty srcset.

A [custom URL generator](../advanced-usage/generating-custom-urls.md) can supply a responsive-image signer. When present, that signer takes precedence over the disk and receives the expiration and options unchanged. Otherwise, signing falls back to the storage disk. Laravel Rust's native disk signer has no options argument, so pass `&[]` for native signing. Nonempty options require a custom responsive-image signer and return an error without one. Options are never silently ignored.
