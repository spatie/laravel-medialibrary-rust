---
title: Generating custom URLs
weight: 9
---

Whenever you call `get_url`, Media Library asks the media's disk for the URL. If you registered a `UrlGenerator`, it asks your generator instead.

If you serve files through application routes, deliver private files, or follow another URL policy, you can write your own URL generator by implementing `UrlGenerator`:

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

The `version` argument is only set when `version_urls` is enabled in the config. It holds the media's `updated_at` timestamp.

Then register your generator with `library.url_generator(Routes)`.

For expiring links, also implement `temporary_url`. `get_temporary_url` calls it when a generator is registered. The default implementation returns an error.

For [temporary responsive image URLs](../responsive-images/getting-started-with-responsive-images.md#responsive-images-on-a-private-disk), implement `responsive_image_temporary_url`. It receives the responsive image's disk, saved storage path, expiration as Unix seconds, and signing options as `&[(&str, &str)]`. Return `Some(Ok(url))` for a signed URL or `Some(Err(error))` if signing fails. Either result takes precedence over disk signing, independently of `temporary_url`.

The default returns `None`, which lets the storage disk sign the URL. Laravel Rust's native disk signer doesn't accept options, so that fallback requires an empty options slice. A signer receives nonempty options unchanged, such as `&[("ResponseContentType", "image/jpeg")]`. Media Library never appends options to an already signed URL.
