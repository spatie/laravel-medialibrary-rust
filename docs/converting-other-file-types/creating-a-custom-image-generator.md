---
title: Creating a custom image generator
weight: 2
---

- Implement a generator to create image previews of another file type. Generators return images, not arbitrary document formats.
- This example delegates PowerPoint rendering to an application-supplied renderer.

## Creating a custom image generator

- Implement `ImageGenerator`. `supports` selects MIME types; `generate` returns an encoded image:

```rust
use spatie_medialibrary::{Conversion, ImageGenerator, Result};

struct PowerPoint {
    render: fn(&[u8]) -> Result<Vec<u8>>,
}

impl ImageGenerator for PowerPoint {
    fn supports(&self, mime: &str) -> bool {
        matches!(mime, "application/vnd.ms-powerpoint"
            | "application/vnd.openxmlformats-officedocument.presentationml.presentation")
    }

    fn generate(&self, bytes: &[u8], _mime: &str, _conversion: &Conversion) -> Result<Vec<u8>> {
        (self.render)(bytes)
    }
}
```

- Supply a presentation renderer as `render`. Return PNG bytes so the processor can apply the requested conversion.

## Registering the custom generator

- Add it to `GeneratingProcessor::new().with_generator(generator)`, then pass the processor to `library.image_processor(processor)`. The first matching generator is used.

## Passing configuration to a custom image generator

- Store configuration in the generator's fields, including its renderer, executable path or rendering options.

## Using a generator for one model

- Configure the processor on the library instance handling that model. Other libraries can use different processors.
- Register the same processor in maintenance processes that regenerate those files.
