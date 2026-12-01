---
title: Downloading multiple files
weight: 2
---

- Return a native `Streamed` response with `zip_response`. Sources spool before output; the archive uses bounded channels. Allow temporary disk capacity for all selected files:

```rust
let downloads = library.get_media(&your_model, "images").await?;
let response = library.zip_response(&downloads, "my-files.zip", zip::write::SimpleFileOptions::default()).await?;
```

```rust
let mut bytes = Vec::new();
library.download_zip(&[media.clone(), media.clone()], &mut bytes).await?;
let archive = zip::ZipArchive::new(std::io::Cursor::new(bytes))?;
assert_eq!(archive.len(), 2);
```

- Use `download_zip_with_options` for custom ZIP options. Entry names remain unique even for duplicate source names.
- Set the `zip_filename_prefix` [custom property](../advanced-usage/using-custom-properties.md#zip-file-folders) to choose a folder. Unsafe prefixes return an error.
