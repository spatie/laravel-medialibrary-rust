---
title: Optimizing converted images
weight: 3
---

Media Library automatically shrinks converted images by running them through the image optimizers installed on your server.

Optimization only applies to converted images. Your original files are left untouched. To skip optimization for a specific conversion, chain `non_optimized()`:

```rust
use spatie_medialibrary::Conversion;

let thumb = Conversion::new("thumb")
    .width(368).height(232).sharpen(10.)
    .non_optimized();
assert!(!thumb.optimize);
```

The package uses these optimizers when they are available:

- JpegOptim
- Pngquant
- Optipng
- SVGO
- Gifsicle
- Cwebp
- Avifenc

See [the installation page](../installation-setup.md#setting-up-optimization-tools) for how to install them.

## Which tools do what?

Media Library picks the right optimizer for each image format automatically. Unlike the PHP package, the JPEG, PNG, WebP and AVIF settings follow the conversion's `quality`, which defaults to 85.

### JPGs

JPGs run through [JpegOptim](http://freecode.com/projects/jpegoptim) with:

- `-m85`: sets the maximum quality to the conversion's quality, 85% by default
- `--force`: ensures progressive encoding runs even if the output is slightly larger
- `--strip-all`: strips metadata such as comments and EXIF data
- `--all-progressive`: produces a progressive JPEG, which can be downloaded in multiple passes of increasing detail

### PNGs

PNGs run through two tools in sequence. First, [Pngquant 2](https://pngquant.org/) runs with `--quality` set to the conversion's quality and `--force`. Then [Optipng](http://optipng.sourceforge.net/) runs with:

- `-i0`: produces a non-interlaced image
- `-o2`: sets optimization level 2, which tries multiple IDAT compression settings
- `-quiet`: suppresses output

### SVGs

SVGs are minified with [SVGO](https://github.com/svg/svgo) using its installed default configuration.

SVGO can occasionally break complex SVGs, so inspect your optimized files. Sara Soueidan has a [great write-up on SVGO](https://www.sarasoueidan.com/blog/svgo-tools/) if you run into issues.

### GIFs

GIFs are optimized with [Gifsicle](http://www.lcdf.org/gifsicle/) using `-b` (modify in place) and `-O3`. The `-O3` option sets Gifsicle's maximum optimization level, which is the slowest but gives the best results.

### WebP

WebP images are optimized with Cwebp using `-m 6 -pass 10 -mt`, with `-q` set to the conversion's quality.

### AVIF

AVIF images are optimized with Avifenc using constant quality (`-a end-usage=q`) with a `cq-level` derived from the conversion's quality, SSIM tuning (`-a tune=ssim`), and all available CPU cores (`-j all`).
