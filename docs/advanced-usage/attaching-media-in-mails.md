---
title: Attaching media in mails
weight: 9
---

- Use `attachment` to create a native `laravel::mail::Attachment` backed by a named disk:

```rust
let attachment = library.attachment(&media, "")?;
let thumbnail = library.attachment(&media, "thumb")?;
```

- The framework reads storage when sending. Framework 0.1.0 has no SMTP delivery; choose a supported application transport.
