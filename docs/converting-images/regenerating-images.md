---
title: Regenerating images
weight: 4
---

When you add or change a conversion, previously uploaded media won't update on its own. Register your current definitions, then run the `media-library:regenerate` command to rebuild them:

```sh
your-app media-library:regenerate Article photos --only=thumb,preview --only-missing --queue-all --force
```

This example regenerates the `thumb` and `preview` conversions for media in the `photos` collection of `Article` models. The model type and collection name are both optional positional arguments.

Here's what each option does:

- `--only` regenerates one or more named conversions instead of all of them.
- `--only-missing` skips conversions that already exist on disk.
- `--with-responsive-images` regenerates the original's responsive images as well.
- `--ids=1,2` limits the command to specific media IDs.
- `--starting-from-id=100` starts at a given media ID, inclusive. Add `--exclude-starting-id` (or `-X`) to start right after it.
- `--queue-all` pushes every conversion onto the queue, even ones marked `non_queued()`. Without it, the command runs the conversions itself.
- `--force` is required in production.

All selection options combine, so `--ids` and `--starting-from-id` both apply when you pass them together. See [maintenance](../advanced-usage/maintenance.md) for the other maintenance commands.

You can also regenerate a single media item from your code:

```rust
let regenerated = library.regenerate(id, &["thumb"], false).await?;
assert!(regenerated.has_generated_conversion("thumb"));
```

The second argument holds the conversion names, and an empty slice selects all definitions. The final argument selects missing conversions only. To rebuild responsive variants, call `generate_responsive_images(id, conversion).await?`.

After a successful replacement, Media Library removes the superseded derivatives once the transaction commits. Files left behind by interrupted attempts aren't removed automatically. Reclaim them with an explicit-prefix sweep while your writers are stopped.
