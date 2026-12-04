---
title: Downloading a single file
weight: 1
---

To let a user download a file, return a streaming response from an authorized download handler:

```rust
let response = library.response(&media, "", false)?;
```

`response` returns a native `FileResponse`. It sets the download filename and streams the file, so the whole file is never loaded into memory. For the original file, it uses the MIME type stored on the media. To download a derivative, pass a conversion name instead of `""`.

If you want to render the file inline in the browser or pick a conversion that is ready, see [outputting media](../advanced-usage/outputting-media.md).

If you need more control, `stream(&media, "").await?` returns a native `ReadFile` with the file's metadata and an async byte stream.
