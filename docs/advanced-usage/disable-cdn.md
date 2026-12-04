---
title: Disable CDN
weight: 12
---

Media Library doesn't load anything from a CDN, so there is nothing to disable. The renderer never loads CDN assets.

The service provider serves the embedded `responsive.js` and `responsive.css` files at `/vendor/media-library/`. Link them in a Laravel view with `vendor_asset('media-library', 'responsive.js')` and `vendor_asset('media-library', 'responsive.css')`, and load the script as a module. See [responsive images](../responsive-images/getting-started-with-responsive-images.md#progressive-image-loading) for the view markup.

To override either file, place your own version in `public/vendor/media-library/` in your application.

To change the URLs of the images themselves, configure the disk's public URL or register a [custom URL generator](generating-custom-urls.md).
