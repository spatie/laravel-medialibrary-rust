---
title: Ordering media
weight: 6
---

- New media follows the existing collection's highest order value. Retrieval sorts by `order_column`, then ID.
- Call `set_new_order` to reorder selected items:

```rust
library.set_new_order(&your_model, &[id], 10).await?;
```

- The first ID gets the starting order, the next gets that value plus one, and so on. Omitted media keeps its order.
- Change `order_column` directly and save for a single item:

```rust
media.order_column = 10;
library.save(&mut media).await?;
```
