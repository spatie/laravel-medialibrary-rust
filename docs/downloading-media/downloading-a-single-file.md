---
title: Downloading a single file
weight: 1
---

- Return a streaming response from an authorized download handler:

```rust
let response = library.response(&media, "", false)?;
```

- The response sets the download filename and MIME type without loading the entire file into memory.
- Pass a conversion name instead of `""` for a derivative.
- Use `stream(&media, "").await?` for a native `ReadFile` with metadata and an async byte stream. `response` returns a native `FileResponse`.

## Are you a visual learner?

- Watch [Downloading files](https://www.youtube.com/watch?v=cVcN03MWTb4).
