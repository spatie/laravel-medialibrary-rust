---
title: Using a custom directory structure
weight: 5
---

- Default paths start with the media ID. Originals and derivative attempts have unique keys:

```text
1/{uuid}/photo.jpg
1/conversions/{attempt-uuid}/photo-thumb.jpg
1/responsive-images/{uuid}-320x200.jpg
2/{uuid}/photo.jpg
```

- Separate keys allow duplicate filenames without overwriting existing files.
- Implement `PathGenerator` to change the directory structure:

```rust
use spatie_medialibrary::{Media, PathGenerator};

struct UuidPaths;

impl PathGenerator for UuidPaths {
    fn directory(&self, media: &Media) -> String {
        format!("media/{}", media.uuid)
    }
}
```

- Register it with `library.path_generator(UuidPaths)`. Override `conversions_directory` and `responsive_directory` to change derivative directories. Return relative paths unique to each media item.

### Model-specific paths

- Use `media.owner.kind` in the generator to choose paths by model kind.

### Registering a generator

- Construct and register the generator when setting up the library. Pass application dependencies through its fields.
- Use `DefaultPathGenerator { prefix: "media".into() }` for a shared prefix without a custom generator.
- Changing the generator does not move existing files. Their saved paths remain in use.

## Are you a visual learner?

- Watch [Custom paths](https://www.youtube.com/watch?v=hCXtDyGcPSo).
