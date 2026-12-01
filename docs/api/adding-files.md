---
title: Adding files
weight: 1
---

- Start an adder with an owner and input, configure it, then finish asynchronously:

```rust
let media = library.add_media(&your_model, &path_to_file)?
    .using_name("Photo")
    .with_custom_properties(json!({"credit": "Ada"}))
    .preserving_original()
    .to_media_collection("images", None).await?;
```

## Sources

- `add_media(owner, path)?` reads a local file and removes the source after commit.
- `copy_media(owner, path)?` preserves the local source.
- `add_media_from_bytes(owner, name, bytes)` takes owned in-memory bytes.
- `add_media_from_string(owner, text)` takes UTF-8 text and defaults to `text.txt`.
- `add_media_from_stream(owner, name, reader)?` spools a bounded `Read` input.
- `add_media_from_base64(owner, name, encoded)?` accepts strict base64 or a base64 data URI.
- `add_media_from_url(owner, url).await?` caps HTTP(S) input; the app must enforce SSRF rules.
- `add_media_from_disk(owner, disk, key).await?` reads a named disk and removes the source after commit.
- `add_media_from_upload(owner, &upload)?` reads a native `UploadedFile` and preserves its source.
- Multipart parsing belongs to the framework. Iterate its uploaded-file values for multiple uploads:

```rust
let media = library.add_media_from_stream(&your_model, "readme.txt", std::io::Cursor::new("hello"))?
    .using_file_name("greeting.txt")
    .to_media_collection("documents", None).await?;
assert_eq!(library.download(&media, "").await?.bytes, b"hello");
```

## Options

- Chain `using_name`, `using_file_name`, `preserving_original`, `with_custom_properties`, `with_manipulations`, `storing_conversions_on_disk`, `with_responsive_images` and `set_order` on the adder. Setters consume and return it; unused adders produce a compiler warning.
- Call `to_media_collection(collection, disk).await?` to validate and persist. An explicit disk overrides collection and global settings.
- Configure cloud disks in the application. The native disk API does not accept arbitrary per-object write headers.
