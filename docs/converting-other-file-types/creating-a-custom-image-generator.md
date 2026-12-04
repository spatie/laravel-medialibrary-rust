---
title: Creating a custom image generator
weight: 2
---

If you want previews for a file type that isn't supported out of the box, you can write your own image generator.

Image generators only produce images of a file. Converting files into non-image formats isn't supported.

In this example, we'll create a generator that turns PowerPoint presentations into images. It hands the actual rendering to a renderer that your application supplies.

## Creating a custom image generator

Implement the `ImageGenerator` trait. The `supports` method decides which MIME types the generator handles, and `generate` returns an encoded image:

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

Supply your presentation renderer as `render`. It should return PNG bytes, so the processor can apply the requested conversion to the result.

## Registering the custom generator

Add your generator with `GeneratingProcessor::new().with_generator(generator)`, then pass the processor to `library.image_processor(processor)`. The processor tries your generators before the built-in raster processor, and uses the first generator that supports the file's MIME type.

## Passing configuration to a custom image generator

Store any configuration in your generator's fields, such as its renderer, an executable path or rendering options.

## Using a generator for one model

The processor belongs to a library instance, so configure it on the library that handles that model. Other libraries can use different processors.

Remember to register the same processor in the maintenance processes that regenerate those files.
