---
title: Moving media
weight: 7
---

- Use `move_media` to move a file to another model:

```rust
let media_item = library.get_first_media(&your_model, "images").await?.unwrap();
let moved_media_item = library.move_media(media_item.id, &another_model, "new-collection", Some("conversions")).await?;
```

- Register the destination model's conversions before moving. The new media retains its UUID, name and custom properties and runs those conversions.

## Copying media

- Use `copy_to` to copy a file with a new UUID while retaining the original:

```rust
let media_item = library.get_first_media(&your_model, "images").await?.unwrap();
let copied_media_item = library.copy_to(media_item.id, &another_model, "new-collection", Some("conversions")).await?;
```
