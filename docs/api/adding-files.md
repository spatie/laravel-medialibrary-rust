---
title: Adding files
weight: 1
---

Adding a file follows a simple three-step chain. You start an adder with an owner and an input, configure it with option methods, and then finish it asynchronously:

```rust
let media = library.add_media(&your_model, &path_to_file)?
    .using_name("Photo")
    .with_custom_properties(json!({"credit": "Ada"}))
    .preserving_original()
    .to_media_collection("images", None).await?;
```

## Sources

These methods on `MediaLibrary` start an adder:

- `add_media(owner, path)?` reads a local file. The source is removed after the transaction commits.
- `copy_media(owner, path)?` does the same, but keeps the local source.
- `add_media_from_bytes(owner, name, bytes)` takes owned in-memory bytes.
- `add_media_from_string(owner, text)` takes UTF-8 text. The filename defaults to `text.txt`.
- `add_media_from_stream(owner, name, reader)?` spools any `Read` input to a temporary file, up to the configured maximum file size.
- `add_media_from_base64(owner, name, encoded)?` accepts strict base64 or a base64 data URI.
- `add_media_from_url(owner, url).await?` downloads an HTTP(S) file, capped at the maximum file size.
- `add_media_from_disk(owner, disk, key).await?` reads a file from a named disk. The source is removed after the transaction commits.
- `add_media_from_upload(owner, &upload)?` reads a native `UploadedFile` and keeps its source.

`add_media_from_url` fetches whatever URL you pass it. Your application has to enforce its own SSRF rules before it passes in a URL from an untrusted source.

Multipart parsing belongs to the framework. To add several uploads, iterate over its uploaded file values and start an adder for each one.

Here's an example that adds a stream and overrides its filename:

```rust
let media = library.add_media_from_stream(&your_model, "readme.txt", std::io::Cursor::new("hello"))?
    .using_file_name("greeting.txt")
    .to_media_collection("documents", None).await?;
assert_eq!(library.download(&media, "").await?.bytes, b"hello");
```

## Options

You can chain these methods on the adder:

- `using_name`
- `using_file_name`
- `preserving_original`
- `with_custom_properties`
- `with_manipulations`
- `storing_conversions_on_disk`
- `with_responsive_images`
- `set_order`

Each setter consumes the adder and returns it. If you create an adder and never finish it, the compiler warns you.

## Finishing

Call `to_media_collection(collection, disk).await?` to validate the file and store it. When you pass a disk, it overrides both the collection's disk and the global default.

Configure cloud disks in your application. The native disk API does not accept arbitrary write headers per object.
