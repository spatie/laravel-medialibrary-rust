---
title: Regenerating images
weight: 4
---

- Register current definitions before regenerating. Changing a definition does not rewrite existing files automatically:

```sh
your-app media-library:regenerate Article photos --only=thumb,preview --only-missing --queue-all --force
```

- Use `--ids=1,2`, `--starting-from-id=100`, and `--exclude-starting-id` for selection. Omit `--queue-all` for in-command execution. Production commands require `--force`. See [maintenance](../advanced-usage/maintenance.md).

```rust
let regenerated = library.regenerate(id, &["thumb"], false).await?;
assert!(regenerated.has_generated_conversion("thumb"));
```

- An empty name slice selects all definitions; the final argument selects missing-only. Call `generate_responsive_images(id, conversion).await?` for responsive variants.
- Successful replacements remove superseded derivatives after commit. Reclaim files left by interrupted attempts with an explicit-prefix sweep while writers are stopped.
