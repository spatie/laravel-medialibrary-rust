---
title: Outputting media
weight: 5
---

To send a media file to the browser from an authorized handler, call `response`. It returns a streaming download response:

```rust
let response = library.response(&media, "", false)?;
```

The last argument controls the `Content-Disposition` header. Passing `false` sets `Content-Disposition: attachment`, so the browser downloads the file. Pass `true` to display the file inline, such as a PDF or image:

```rust
let response = library.response(&media, "", true)?;
```

Both responses stream the file instead of loading it into memory. The second argument is a conversion name. An empty string serves the original file, and a conversion name serves that derivative:

```rust
let response = library.response(&media, "thumb", true)?;
```

## Falling back when a conversion isn't ready

There is no response method that picks the first available conversion for you. Instead, check `has_generated_conversion` for each conversion name in your preferred order, and pass the first generated name to `response`. If none of them is ready, pass `""` to serve the original file. If you need a URL rather than a response, `get_available_url` does this check for you.
