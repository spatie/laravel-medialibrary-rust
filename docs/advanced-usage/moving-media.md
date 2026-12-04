---
title: Moving media
weight: 7
---

You can move a media item from one model (or collection or disk) to another with `move_media`:

```rust
let media_item = library.get_first_media(&your_model, "images").await?.unwrap();
let moved_media_item = library.move_media(media_item.id, &another_model, "new-collection", Some("conversions")).await?;
```

Under the hood, `move_media` copies the file to the other model and deletes the original media, all in one transaction. The new media keeps the UUID, name, order, custom properties and manipulations of the original. Unlike in PHP, the UUID is retained. On a PHP-layout media table it gets a new UUID. The last argument is an optional disk, and there is no argument to rename the file.

Register the destination model's conversions before you move. The moved media runs those conversions.

## Copying media

To duplicate a media item onto another model while keeping the original intact, use `copy_to`. The copy gets a new UUID:

```rust
let media_item = library.get_first_media(&your_model, "images").await?.unwrap();
let copied_media_item = library.copy_to(media_item.id, &another_model, "new-collection", Some("conversions")).await?;
```
