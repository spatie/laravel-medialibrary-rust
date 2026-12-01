---
title: Using custom properties
weight: 2
---

- Pass a JSON object when adding a file to store custom properties:

```rust
use serde_json::json;
let media_item = library.add_media(&your_model, &path_to_file)?
    .with_custom_properties(json!({"primaryColor": "red"}))
    .to_media_collection("default", None).await?;
```

- Read and change properties with these methods:

```rust
use serde_json::json;
assert!(media_item.has_custom_property("primaryColor"));
assert_eq!(media_item.get_custom_property("primaryColor"), Some(&json!("red")));

assert!(!media_item.has_custom_property("does not exist"));
assert_eq!(media_item.get_custom_property("does not exist"), None);

media_item.set_custom_property("name", json!("value"))?;
media_item.forget_custom_property("name");
```

- Filter a collection with a predicate:

```rust
let filtered_collection = library.get_media_filtered(&your_model, "images", |media| {
    media.get_custom_property("primaryColor") == Some(&json!("red"))
}).await?;

let filtered_collection = library.get_media_filtered(&your_model, "images", |media| {
    media.has_custom_property("primaryColor")
}).await?;
```

- Save changes made after ingestion:

```rust
let mut media_item = library.find(id).await?;
media_item.set_custom_property("name", json!("value"))?;
media_item.forget_custom_property("name");
library.save(&mut media_item).await?;
```

- Choose a default when a property is absent:

```rust
let is_public = media_item.get_custom_property("isPublic").cloned().unwrap_or(json!(false));
```

- Use dot notation for nested properties:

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

- ZIP entries use the archive root by default. Set `zip_filename_prefix` to place an item in a subfolder:

```rust
let mut media_item = library.find(id).await?;
media_item.set_custom_property("zip_filename_prefix", json!("folder/subfolder/"))?;
library.save(&mut media_item).await?;
```
