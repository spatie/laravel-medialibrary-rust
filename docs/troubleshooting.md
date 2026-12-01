---
title: Troubleshooting
weight: 8
---

- Queued conversions and cleanup wait for `queue:work --queue=media`. Run it with the same application configuration and install queue migrations first.
- For native format/filter errors, check installed binaries and codecs. Install ImageMagick 7, Poppler and FFmpeg as needed.
- Unsupported source types are stored without derivatives. Register an appropriate `ImageGenerator` through `GeneratingProcessor` before adding them.
- Private disks may reject public URLs. Supply an authorized URL/signing adapter rather than making the disk public.
- An after-commit error can leave durable media. Look it up and retry the conversion by ID instead of repeating ingestion. See [transactions and retries](storage-and-delivery.md#transactions-and-retries).
