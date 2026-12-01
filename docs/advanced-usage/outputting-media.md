---
title: Outputting media
weight: 5
---

- Return a streaming download response from an authorized handler:

```rust
let response = library.response(&media, "", false)?;
```

- `false` selects `Content-Disposition: attachment`. Use `true` for inline display:

```rust
let response = library.response(&media, "", true)?;
```

- Both responses stream the file. Pass a conversion name to serve a derivative:

```rust
let response = library.response(&media, "thumb", true)?;
```

- Check `has_generated_conversion` in your preferred order and pass the first generated name to `response`. Use `""` for the original if none is ready.
