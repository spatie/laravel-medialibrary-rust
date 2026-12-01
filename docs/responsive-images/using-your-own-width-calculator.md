---
title: Using your own width calculator
weight: 2
---

- Register a `WidthCalculator` with `library.width_calculator(...)` to choose responsive image widths.

### The default calculator

- `FileSizeOptimizedWidthCalculator` estimates widths at roughly 70% of the previous variation's file size. It stops below an estimated 10 KiB or 20 pixels wide.

### Using your own width calculator

- Return positive widths no larger than the source image, without duplicates:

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
