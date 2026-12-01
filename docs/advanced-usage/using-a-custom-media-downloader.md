---
title: Using a custom media downloader
weight: 6
---

- `add_media_from_url` uses the built-in HTTP downloader by default.
- Implement `Downloader` and register it with `library.downloader(...)` for authentication, custom headers or network policy.
- Implement `download(url, maximum)` to return a filename and bytes. For large files, also implement `stream(url, maximum)` to return a filename and an owned `Read + Send` reader.

## Using an HTTP client

- Store a configured client in the downloader, or return a deterministic fixture in tests:

```rust
use spatie_medialibrary::{Downloader, Result};

struct FixtureDownloader;

impl Downloader for FixtureDownloader {
    fn download(&self, _url: &str, _maximum: u64) -> Result<(String, Vec<u8>)> {
        Ok(("fixture.txt".into(), b"file contents".to_vec()))
    }
}
```

- The library checks the resulting file against size and collection rules. Read [URL security](../storage-and-delivery.md#paths-urls-and-html) before accepting user-supplied URLs.
