---
title: Generating custom URLs
weight: 9
---

- `get_url` delegates to the configured disk or a registered `UrlGenerator`.
- Implement `UrlGenerator` for application routes, private delivery or another URL policy:

```rust
use spatie_medialibrary::{Result, UrlGenerator};

struct Routes;

impl UrlGenerator for Routes {
    fn url(&self, _disk: &str, path: &str, version: Option<u64>) -> Result<String> {
        let mut url = url::Url::parse("https://example.com/media/").unwrap();
        url.path_segments_mut().unwrap().pop_if_empty().extend(path.split('/'));
        if let Some(version) = version {
            url.query_pairs_mut().append_pair("v", &version.to_string());
        }
        Ok(url.into())
    }
}

assert_eq!(Routes.url("public", "1/a b.png", None)?, "https://example.com/media/1/a%20b.png");
```

- Register it with `library.url_generator(Routes)`. Implement `temporary_url` for expiring links.
