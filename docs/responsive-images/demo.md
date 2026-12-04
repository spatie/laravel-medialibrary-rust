---
title: Responsive images demo
weight: 5
---

The repository includes an example that shows the responsive images technique used by Media Library. Run `cargo run --locked --example responsive -- /path/to/preview` and serve the generated directory with a static-file server.

Open `index.html` to see progressive loading, or `no-js.html` to see how the image is delivered without JavaScript.

### Try this:

- Throttle your network in Chrome and disable the cache to see this in full effect.
- Start with a small browser and reload the page.
- Make your browser larger to start loading bigger versions.

### What happens?

The initial HTML contains the image's `src` and `srcset`, together with a tiny blurred placeholder.

Once the page is loaded, JavaScript sets `sizes` to the actual width of the image in the layout. The browser then picks a file for that width and the screen's pixel density.

Once the image loads, the placeholder is hidden.
