---
title: Disable CDN
weight: 12
---

- The provider serves embedded `responsive.js` and `responsive.css` at `/vendor/media-library/`. Link them with `vendor_asset('media-library', 'responsive.js')` and `vendor_asset('media-library', 'responsive.css')` in a Laravel view. Load the script as a module. The renderer does not load CDN assets.
- Override a file by placing it in `public/vendor/media-library/` in your application. See [responsive images](../responsive-images/getting-started-with-responsive-images.md#progressive-image-loading) for the view markup.
- Configure the disk's public URL or a [custom URL generator](generating-custom-urls.md) to change image URLs.
