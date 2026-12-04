---
title: Storing media specific manipulations
weight: 3
---

Sometimes you only want to tweak a single image rather than every image on a model. For example, one uploaded photo might be sideways and need a 90-degree rotation.

You can attach media-specific manipulations when adding a file with `with_manipulations`. The first argument is a conversion name, and the second is a list of `Manipulation` values:

```rust
library.add_media(&your_model, &path_to_file)?
    .with_manipulations("thumb", vec![Manipulation::Rotate90])
    .to_media_collection("images", None).await?;
```

The library runs your media-specific manipulations first, then applies the rest of the operations defined on that conversion.

You can also set or update manipulations on an existing media item. Saving it schedules the affected conversions again:

```rust
let mut media_items = library.get_media(&your_model, "images").await?;
media_items[0].manipulations.insert("thumb".into(), vec![Manipulation::Rotate90]);
library.save(&mut media_items[0]).await?;
```

The conversions are scheduled from the model definitions registered in the process that saves the change, so register your current definitions there.

## Targeting multiple conversions

You can set manipulations for several conversions in the same chain:

```rust
library.add_media(&your_model, &path_to_file)?
    .with_manipulations("thumb", vec![Manipulation::Rotate90])
    .with_manipulations("otherConversion", vec![Manipulation::Rotate90])
    .to_media_collection("images", None).await?;
```

## Applying manipulations to all conversions with `*`

If your model defines lots of conversions, repeating the same rotation for every name gets tedious fast. Use `*` to apply manipulations to every conversion on that media item:

```rust
library.add_media(&your_model, &path_to_file)?
    .with_manipulations("*", vec![Manipulation::Rotate90])
    .to_media_collection("images", None).await?;
```

You can combine `*` with conversion-specific entries. Wildcard manipulations always run before conversion-specific ones:

```rust
library.add_media(&your_model, &path_to_file)?
    .with_manipulations("*", vec![Manipulation::Rotate90])
    .with_manipulations("thumb", vec![Manipulation::Grayscale])
    .to_media_collection("images", None).await?;
```
