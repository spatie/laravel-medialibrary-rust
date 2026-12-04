---
title: Ordering media
weight: 6
---

Media Library tracks item order with the `order_column` field. New media gets the collection's highest order value plus one, so new items are appended to the end. When you retrieve media, it is sorted by `order_column`, then by ID. You can also set an item's order when you add it by calling `set_order` on the file adder.

To reorder existing media items, pass their IDs in the desired order to `set_new_order`, along with the starting order:

```rust
library.set_new_order(&your_model, &[id], 10).await?;
```

The first ID gets the starting order, the next one gets that value plus one, and so on. Media you leave out keeps its order. Every ID must belong to the model and appear only once, otherwise `set_new_order` returns an error. The updates are saved in one transaction.

To change the order of a single item, update `order_column` directly and save it:

```rust
media.order_column = 10;
library.save(&mut media).await?;
```
