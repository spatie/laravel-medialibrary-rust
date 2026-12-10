---
title: Naming generated files
weight: 11
---

### Naming original and conversion files

By default, original files keep their input filename without invisible Unicode characters, such as right-to-left overrides and zero-width spaces, as PHP removes them. Conversions are named like this:

```text
{original-stem}-{conversion}.{extension}
```

With `keep_original_image_format`, `jpg`, `jpeg`, `pjpg`, `png`, `gif`, `webp` and `avif` originals keep their extension and format, as in PHP. Other originals, such as BMP, TIFF or SVG, use the conversion's format, `jpg` by default.

To pick a filename when you add a file, use `using_file_name`. To rename an existing original, use `rename_media`. Regenerate the derivatives if you want them to adopt the new basename.

To change the naming policy, implement `FileNamer` and register it with `library.file_namer(...)`:

```rust
use spatie_medialibrary::{FileNamer, Media};

struct ConversionNames;

impl FileNamer for ConversionNames {
    fn conversion_file_name(&self, media: &Media, conversion: &str, extension: &str) -> String {
        format!("{}-{conversion}.{extension}", media.uuid)
    }
}
```

You can also override `original_file_name` for new originals and `download_file_name` for ZIP entries. Return a filename, not a directory. Media Library validates generated names before writing.

Filenames may contain `:`, which PHP's default sanitizer keeps. Windows rejects it, because there it selects a drive or an alternate data stream.

### Naming responsive image files

By default, responsive images are named in this format:

```text
{original-stem}-{conversion}-{width}x{height}.jpg
```

To change these basenames, override `responsive_file_name(&self, media: &Media, conversion: &str, width: u32, height: u32)`. The `conversion` argument is empty for the responsive images of the original. To change their directory, use a [path generator](using-a-custom-directory-structure.md).

Models on a PHP media table use the PHP format instead: `{stem}___{conversion}_{width}_{height}.{extension}`. The conversion is `media_library_original` when it is empty, and the file keeps the base image's format. To mirror a custom PHP namer, override `php_responsive_file_name`. Keep the `___{conversion}_{width}_{height}` suffix, because PHP parses it. On a PHP layout, `rename_media` renames the original and its conversions together. Responsive filenames stay as they are stored in the metadata.
