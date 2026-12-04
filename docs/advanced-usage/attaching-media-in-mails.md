---
title: Attaching media in mails
weight: 9
---

You can turn a media item into a mail attachment with `attachment`. It returns a native `laravel::mail::Attachment` backed by the media's disk. Pass an empty string for the original file, or a conversion name to attach that conversion instead:

```rust
let attachment = library.attachment(&media, "")?;
let thumbnail = library.attachment(&media, "thumb")?;
```

The original file keeps the media item's `mime_type` as its content type. If the conversion has not been generated, `attachment` returns an error.

Nothing is read from storage when you create the attachment. The framework reads the file from the disk when it sends the mail. Framework 0.1.0 has no SMTP delivery, so choose a transport your application supports.
