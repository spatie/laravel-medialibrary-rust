---
title: Downloading multiple files
weight: 2
---

To let users download several files at once, return the native `Streamed` response from `zip_response`:

```rust
let downloads = library.get_media(&your_model, "images").await?;
let response = library.zip_response(&downloads, "my-files.zip", zip::write::SimpleFileOptions::default()).await?;
```

Each source file is spooled to a temporary file before the archive is written, and the archive then streams through bounded channels. Make sure you have enough temporary disk space for all the selected files.

You can also write a ZIP archive to any writer with `download_zip`:

```rust
let mut bytes = Vec::new();
library.download_zip(&[media.clone(), media.clone()], &mut bytes).await?;
let archive = zip::ZipArchive::new(std::io::Cursor::new(bytes))?;
assert_eq!(archive.len(), 2);
```

Entry names stay unique, even when two files share the same name. The package appends a numeric suffix like `photo (1).png` to duplicates. That's why the archive above has two entries.

To organize files into folders inside the ZIP, set the [`zip_filename_prefix` custom property](../advanced-usage/using-custom-properties.md#zip-file-folders) on each media item. An unsafe prefix returns an error.

## Customizing ZIP options

`zip_response` takes the `SimpleFileOptions` as its last argument. For `download_zip`, use `download_zip_with_options` when you want custom ZIP options.
