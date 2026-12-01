---
title: Naming generated files
weight: 11
---

### Naming original and conversion files

- Originals retain their input filename. Conversions use this format:

```text
{original-stem}-{conversion}.{extension}
```

- Use `using_file_name` when adding a file, or `rename_media` to rename an existing original. Regenerate derivatives to adopt a new basename.
- Implement `FileNamer` and register it with `library.file_namer(...)` to change naming policies:

```rust
use spatie_medialibrary::{FileNamer, Media};

struct ConversionNames;

impl FileNamer for ConversionNames {
    fn conversion_file_name(&self, media: &Media, conversion: &str, extension: &str) -> String {
        format!("{}-{conversion}.{extension}", media.uuid)
    }
}
```

- Override `original_file_name` for new originals and `download_file_name` for ZIP entries. Return a filename, not a directory. Generated names are validated before writing.

### Naming responsive image files

- Responsive files use this format:

```text
{original-stem}-{conversion}-{width}x{height}.jpg
```

- Override `responsive_file_name(&self, media: &Media, conversion: &str, width: u32, height: u32)` to change these basenames. `conversion` is empty for original responsive images.
- Use a [path generator](using-a-custom-directory-structure.md) to change their directory.
