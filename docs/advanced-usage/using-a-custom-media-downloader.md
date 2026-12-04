---
title: Using a custom media downloader
weight: 6
---

When you call `add_media_from_url`, the library downloads the file with a dedicated Laravel HTTP client by default. Connections are pooled per downloader, and native HTTP fakes and tracing apply.

The response streams into a temporary file, so the whole body is never buffered in memory. The downloader counts bytes across chunks and rejects oversized responses, even when the server sends no trustworthy `Content-Length`. The entire download is limited to 30 seconds.

Only HTTP(S) URLs without embedded credentials are accepted. Redirects stay enabled, so your application must enforce its own SSRF policy, including for redirect destinations.

## Writing a custom downloader

If you need authentication, custom headers or a network policy, implement `Downloader` and register it with `library.downloader(...)`.

Implement `download(url, maximum)` to return a filename and the bytes. For large files, also implement `stream(url, maximum)` to return a filename and an owned `Read + Send` reader.

Synchronous implementations run on a blocking worker. Async implementations can override `fetch(self: Arc<Self>, url: String, maximum: u64)` and return a boxed future containing a filename and an owned `tempfile::NamedTempFile`. Keep reads bounded and flush writes before you return. The library rechecks the final size and rewinds the file before ingestion.

Direct calls to `HttpDownloader::default().download(...)` or `.stream(...)` stay synchronous and don't use native HTTP fakes. Use `add_media_from_url(...).await` for the Laravel integration.

## Testing URL ingestion

You can fake the outgoing HTTP request and check the stored media through the public API:

```rust
use laravel::http::client;

let http = client::fake()
    .with("https://files.example/note.txt", "downloaded contents")
    .prevent_stray_requests();
let media = library.add_media_from_url(&your_model, "https://files.example/note.txt")
    .await?.to_media_collection("documents", None).await?;
assert_eq!(media.file_name, "note.txt");
assert_eq!(library.download(&media, "").await?.bytes, b"downloaded contents");
http.assert_sent_count(1);
```

## Using an HTTP client

Your downloader can hold a configured client in a field. In tests, it can return a deterministic fixture instead:

```rust
use spatie_medialibrary::{Downloader, Result};

struct FixtureDownloader;

impl Downloader for FixtureDownloader {
    fn download(&self, _url: &str, _maximum: u64) -> Result<(String, Vec<u8>)> {
        Ok(("fixture.txt".into(), b"file contents".to_vec()))
    }
}

library.downloader(FixtureDownloader);
let media = library.add_media_from_url(&your_model, "fixture://note").await?
    .to_media_collection("documents", None).await?;
assert_eq!(library.download(&media, "").await?.bytes, b"file contents");
```

Whatever downloader you use, the library checks the resulting file against the size and collection rules. Read [URL security](../storage-and-delivery.md#paths-urls-and-html) before you accept user-supplied URLs.
