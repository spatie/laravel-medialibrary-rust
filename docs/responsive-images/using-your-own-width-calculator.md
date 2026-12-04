---
title: Using your own width calculator
weight: 2
---

When generating responsive images, Media Library calculates a set of target widths first. You can choose the calculator that picks those widths by registering a `WidthCalculator` with `library.width_calculator(...)`.

### The default calculator

By default, Media Library uses `FileSizeOptimizedWidthCalculator`. It picks target widths so each variation is roughly 70% the file size of the previous one. It stops once the estimated file size drops below 10 KiB or the width goes under 20 pixels. Larger images naturally end up with more variations than smaller ones.

### Using your own width calculator

If you need fixed breakpoints or your own formula, implement `WidthCalculator`. Its `widths` method receives the file size in bytes and the image's width and height. Return positive widths no larger than the source image, without duplicates:

```rust
use spatie_medialibrary::WidthCalculator;
struct Breakpoints;
impl WidthCalculator for Breakpoints {
    fn widths(&self, _size: u64, width: u32, _height: u32) -> Vec<u32> {
        [320, 640, 1280].into_iter().filter(|candidate| *candidate <= width).collect()
    }
}
assert_eq!(Breakpoints.widths(100_000, 900, 600), vec![320, 640]);
```

For a 900 pixel wide image, this calculator returns 320 and 640, because 1280 is wider than the source. Generation fails with an error if a calculator returns zero or a width larger than the source image.
