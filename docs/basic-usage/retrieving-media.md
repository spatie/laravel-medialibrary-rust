---
title: Retrieving media
weight: 3
---

To retrieve the files in a collection, pass its name to `get_media`. Pass `*` to retrieve files across all collections:

```rust
let images = library.get_media(&your_model, "images").await?;
let all = library.get_media(&your_model, "*").await?;
let first = library.get_first_media(&your_model, "images").await?;
let last = library.get_last_media(&your_model, "images").await?;
```

`get_media` returns a `Vec<Media>` sorted by its order column. Since grabbing the first or last item is so common, `get_first_media` and `get_last_media` return an `Option<Media>` directly. To check whether a collection has any media, use `has_media(owner, collection).await?`.

## URLs and paths

You can get the URL or storage location of a `Media` item like this:

```rust
let url = library.get_url(&media, "").await?;
let (disk, key) = library.get_path(&media, "")?;
let thumb_url = library.get_available_url(&media, &["thumb", "preview"]).await?;
```

An empty string selects the original file. Pass a conversion name to get the location of a derivative instead. `get_path` returns a disk name and the relative key on that disk, not a full filesystem path. `get_available_url` returns the URL of the first conversion in the list that has been generated, and falls back to the original.

If you need a temporary URL, use `get_temporary_url(...).await`. The final argument is the expiry time as a Unix timestamp. This only works on disks that support signed URLs. When the disk can't sign URLs, you get an error.

For responsive images on a private disk, use [`get_temporary_srcset`](../responsive-images/getting-started-with-responsive-images.md#responsive-images-on-a-private-disk).

## Loading media for many owners

To load one collection for many owners, such as the rows of a listing, use `get_media_for_owners`. It runs one query per owner type. Results follow the owners' order, and owners without media get an empty list:

```rust
let listed = library
    .get_media_for_owners(&[your_model.clone(), another_model.clone()], "images")
    .await?;
assert_eq!(listed[0][0].id, media.id);
assert!(listed[1].is_empty());
```

Each result is ordered by `order_column`, then media ID, just like `get_media`. Pass `*` for every collection. Repeating an owner returns the same media list at each matching input position, without duplicating rows within those lists.

Both built-in table layouts batch queries. Custom repositories inherit one query per distinct owner unless they override `Repository::get_many`. Split very large owner lists into batches that fit your database's bound-parameter limit.

## Names and filenames

Every `Media` item has a `name` and a `file_name`. You can change the name and save the media like this:

```rust
media.name = "New name".into();
library.save(&mut media).await?;
let renamed = library.rename_media(media.id, "new-name.png").await?;
assert_eq!(renamed.file_name, "new-name.png");
```

`save` rejects a stale revision, so reload the media if someone else changed it in the meantime. It also refuses direct changes to the storage location or the owner. Use `move_media` to move media to another owner, collection or disk.

To change the filename, call `rename_media`. This renames the original file. Existing derivatives keep their saved keys until you regenerate them.

## Deleting media

You can delete a single media item by its id:

```rust
library.delete_media(media.id).await?;
assert!(library.find(media.id).await.is_err());
```

The row is removed right away, and a job cleans up the exact files that belonged to it. Run `queue:work --queue=media` to process those jobs.

Deleting the owner model only removes its media when you add the hook described in [preparing your model](preparing-your-model.md). Framework 0.1.0 has no native soft deletes.

To delete every file in a collection, use `clear_media_collection`. To delete everything except a few items, pass their ids to `clear_media_collection_except`:

```rust
let first = library.get_first_media(&your_model, "images").await?.unwrap();
library.clear_media_collection_except(&your_model, "images", &[first.id]).await?;
library.clear_media_collection(&your_model, "images").await?;
```
