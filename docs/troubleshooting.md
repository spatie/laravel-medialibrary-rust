---
title: Troubleshooting
weight: 8
---

Here are a few common issues and how to solve them.

## Conversions or cleanup never happen

Queued conversions and file cleanup wait for a worker started with `queue:work --queue=media`. Run it with the same application configuration as your web process, and install the queue migrations first.

## Format or filter errors

When a native format or filter fails, check which binaries and codecs are installed. Install ImageMagick 7, Poppler and FFmpeg as needed.

## A file is stored without derivatives

Media Library stores files of unsupported types without generating derivatives. To get derivatives for such a type, register an appropriate `ImageGenerator` through `GeneratingProcessor` before you add the files.

## URLs on a private disk don't work

Private disks may reject public URLs. Supply an authorized URL or signing adapter instead of making the disk public.

## An error is returned after the media was saved

An error that happens after the commit can leave the media durably stored. Look the media up and retry the conversion by its ID, instead of adding the file again. See [transactions and retries](storage-and-delivery.md#transactions-and-retries).
