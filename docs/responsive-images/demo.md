---
title: Responsive images demo
weight: 5
---

- Run `cargo run --locked --example responsive -- /path/to/preview` and serve the generated directory with a static-file server.
- Open `index.html` for progressive loading, or `no-js.html` for delivery without JavaScript.

### Try this:

- Throttle your network in Chrome and disable the cache.
- Start with a small browser and reload the page.
- Make the browser larger to load bigger versions.

### What happens?

- The initial HTML contains the image's `src` and `srcset`, with a tiny blurred placeholder.
- JavaScript sets `sizes` to the image's width in the layout.
- The browser chooses a file for that width and its pixel density.
- Once the image loads, the placeholder is hidden.
