---
title: Using custom properties
weight: 2
---

You can attach arbitrary metadata to a media item by passing a JSON object to `with_custom_properties`:

```rust
use serde_json::json;
let media_item = library.add_media(&your_model, &path_to_file)?
    .with_custom_properties(json!({"primaryColor": "red"}))
    .to_media_collection("default", None).await?;
```

Work with custom properties on any `Media` value using these methods:

```rust
use serde_json::json;
assert!(media_item.has_custom_property("primaryColor"));
assert_eq!(media_item.get_custom_property("primaryColor"), Some(&json!("red")));

assert!(!media_item.has_custom_property("does not exist"));
assert_eq!(media_item.get_custom_property("does not exist"), None);

media_item.set_custom_property("name", json!("value"))?;
media_item.forget_custom_property("name");
```

`get_custom_property` returns an `Option`, so a missing property is `None`. `set_custom_property` adds or updates a property, and returns an error if the key contains an empty segment. `forget_custom_property` removes a property.

## Filtering collections by custom properties

Pass a predicate to `get_media_filtered`:

```rust
let filtered_collection = library.get_media_filtered(&your_model, "images", |media| {
    media.get_custom_property("primaryColor") == Some(&json!("red"))
}).await?;

let filtered_collection = library.get_media_filtered(&your_model, "images", |media| {
    media.has_custom_property("primaryColor")
}).await?;
```

## Saving changes

When you change custom properties on an existing media item, remember to save it:

```rust
let mut media_item = library.find(id).await?;
media_item.set_custom_property("name", json!("value"))?;
media_item.forget_custom_property("name");
library.save(&mut media_item).await?;
```

## Default values

`get_custom_property` takes no default argument. Choose a default yourself when a property is absent:

```rust
let is_public = media_item.get_custom_property("isPublic").cloned().unwrap_or(json!(false));
```

## Nested properties

Dot notation works for nested properties:

```rust
let media_item = library.add_media(&your_model, &path_to_file)?
    .with_custom_properties(json!({"group": {"primaryColor": "red"}}))
    .to_media_collection("default", None).await?;

assert!(media_item.has_custom_property("group.primaryColor"));
assert_eq!(media_item.get_custom_property("group.primaryColor"), Some(&json!("red")));
assert!(!media_item.has_custom_property("nested.does-not-exist"));
assert_eq!(media_item.get_custom_property("nested.does-not-exist"), None);
```

<a id="zip-file-folders"></a>

## ZIP file folders

By default, every file is placed in the root of a downloaded ZIP archive. To group an item into a subfolder inside the archive, set the `zip_filename_prefix` custom property:

```rust
let mut media_item = library.find(id).await?;
media_item.set_custom_property("zip_filename_prefix", json!("folder/subfolder/"))?;
library.save(&mut media_item).await?;
```
