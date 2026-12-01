---
title: Optimizing converted images
weight: 3
---

- Conversions run through installed image optimizers; original files are not modified.
- Use `non_optimized()` to skip optimization:

```rust
use spatie_medialibrary::Conversion;

let thumb = Conversion::new("thumb")
    .width(368).height(232).sharpen(10.)
    .non_optimized();
assert!(!thumb.optimize);
```

- Supported tools are JpegOptim, Pngquant, Optipng, SVGO, Gifsicle, Cwebp and Avifenc. See [installation](../installation-setup.md#setting-up-optimization-tools).

## Are you a visual learner?

- Watch the [video course](https://spatie.be/courses/discovering-laravel-media-library) for an introduction to image optimization.

## Which tools will do what?

- The optimizer selects tools by image format.

### JPGs

- JPEGs use [JpegOptim](http://freecode.com/projects/jpegoptim) with these options:

- `-m85`: limits quality to 85%.
- `--strip-all`: this strips out all text information such as comments and EXIF data.
- `--all-progressive`: this will make sure the resulting image is a progressive one, meaning it can be downloaded using multiple passes of progressively higher details.

### PNGs

- PNGs use [Pngquant 2](https://pngquant.org/) with its default options, then [Optipng](http://optipng.sourceforge.net/) with these options:

- `-i0`: this will result in a non-interlaced, progressive scanned image.
- `-o2`: this sets the optimization level to two (multiple IDAT compression trials).

### SVGs

- SVGs use [SVGO](https://github.com/svg/svgo) with its installed default configuration.
- Inspect optimized SVGs for changes. See [Sara Soueidan's article on SVGO](https://www.sarasoueidan.com/blog/svgo-tools/).

### GIFs

- GIFs use [Gifsicle](http://www.lcdf.org/gifsicle/) with this option:

- `-O3`: this sets the optimization level to Gifsicle's maximum, which produces the slowest but best results.

- WebP and AVIF files use Cwebp and Avifenc respectively.
