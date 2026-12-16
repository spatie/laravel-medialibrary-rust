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

### Copying media together with its conversions

The `copy_to` method generates all conversions and responsive images of the copied media from scratch. When the model you copy to defines the same conversions as the original, you can use `copy_with_conversions` to copy the files that were already generated instead.

```rust
let copied_media_item = library.copy_with_conversions(media_item.id, &another_model, "new-collection", None, None).await?;
```

On S3 compatible disks the files are copied on the server, with up to ten requests running at the same time. Copied files use the same `upload_visibility` adapter as newly generated files. Without an adapter, the S3 bucket policy decides who can read them.

Conversions are matched by name and output format. A conversion is generated as usual when it was not generated for the original yet, when the destination defines it with another file format, or when its file cannot be copied. All conversions are generated again when the conversions of the copy are stored on a different disk than the conversions of the original.

Register equivalent conversion definitions for both models before copying. Changes to dimensions, watermarks and other manipulations are not detected. Use `copy_to` when those definitions differ.

Responsive images are copied only when the destination conversion or collection enables them. When any file in a conversion's responsive images cannot be copied, that conversion and its responsive images are generated again. The final argument accepts a new file name. Renaming generates the original's responsive images again so their names match.

```rust
let copied_media_item = library.copy_with_conversions(media_item.id, &another_model, "new-collection", None, Some("new-name.png")).await?;
```
