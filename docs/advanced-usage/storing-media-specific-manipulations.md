---
title: Storing media specific manipulations
weight: 3
---

- Use `with_manipulations` for operations on one media item instead of every item using a conversion:

```rust
library.add_media(&your_model, &path_to_file)?
    .with_manipulations("thumb", vec![Manipulation::Rotate90])
    .to_media_collection("images", None).await?;
```

- Media-specific manipulations run before the named conversion's operations.
- Save changed manipulations on an existing media item to schedule its conversions again:

```rust
let mut media_items = library.get_media(&your_model, "images").await?;
media_items[0].manipulations.insert("thumb".into(), vec![Manipulation::Rotate90]);
library.save(&mut media_items[0]).await?;
```

- Register current model definitions in the process making the change.
- Set manipulations for several conversions in the same chain:

```rust
library.add_media(&your_model, &path_to_file)?
    .with_manipulations("thumb", vec![Manipulation::Rotate90])
    .with_manipulations("otherConversion", vec![Manipulation::Rotate90])
    .to_media_collection("images", None).await?;
```

- Use `*` to apply manipulations to every conversion:

```rust
library.add_media(&your_model, &path_to_file)?
    .with_manipulations("*", vec![Manipulation::Rotate90])
    .to_media_collection("images", None).await?;
```

- Wildcard manipulations run before conversion-specific media manipulations:

```rust
library.add_media(&your_model, &path_to_file)?
    .with_manipulations("*", vec![Manipulation::Rotate90])
    .with_manipulations("thumb", vec![Manipulation::Grayscale])
    .to_media_collection("images", None).await?;
```
