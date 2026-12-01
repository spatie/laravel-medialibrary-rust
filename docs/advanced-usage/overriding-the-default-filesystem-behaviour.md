---
title: Filesystem behavior
weight: 10
---

- Configure disks through `config.filesystems`. File operations use `laravel::storage::disk(name)`; the framework owns local and cloud storage behavior.
- Use a [path generator](using-a-custom-directory-structure.md), [file namer](naming-files.md) or [removal strategy](using-a-custom-file-removal-strategy.md) for package-specific policies.
- Framework 0.1.0 disk writes do not expose arbitrary per-object storage headers.
