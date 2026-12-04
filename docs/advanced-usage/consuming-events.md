---
title: Consuming events
weight: 8
---

Media Library dispatches four typed events through the framework dispatcher. You can listen for them in your application.

### `MediaEvent`

`spatie_medialibrary::MediaEvent { name, media }`

This event carries the generic lifecycle notifications. The `name` field tells you what happened:

- `media.added`: a media item was stored
- `media.deleted`: a media item was deleted
- `media.conversion_will_start`: a conversion is about to run
- `media.conversion_completed`: a conversion finished
- `media.responsive_images_generated`: responsive images were generated

### `ConversionWillStart`

`spatie_medialibrary::ConversionWillStart { media, conversion }`

Dispatched right before a conversion starts. The `conversion` field holds the resolved conversion, including its manipulations.

### `ConversionCompleted`

`spatie_medialibrary::ConversionCompleted { media, conversion, path }`

Dispatched after a conversion finishes. The `path` field holds the persisted output path, and `media` is the updated snapshot.

### `CollectionCleared`

`spatie_medialibrary::CollectionCleared { owner, collection, excluded }`

Dispatched after a collection is cleared. The `excluded` field holds the IDs you deliberately preserved with `clear_media_collection_except`.

## Listening for events

Register listeners with `Application::configure().with_events(...)`:

```rust
use laravel::{Application, event::Event};
use spatie_medialibrary::MediaEvent;

let app = Application::configure()
    .with_events(|events, _| {
        events.listen(|event: Event<MediaEvent>| async move {
            println!("{}: {}", event.name, event.media.id);
        });
    })
    .create();
```

Ordinary listeners wait for the transaction to commit, and they are discarded on rollback. They are not a durable event outbox. If a listener opts into at-dispatch delivery, it owns its rollback behavior. See [transaction guarantees](../storage-and-delivery.md#transactions-and-retries) for the details.

You listen for the detailed conversion payload in the same way:

```rust
use laravel::{Application, event::Event};
use spatie_medialibrary::ConversionCompleted;

let app = Application::configure()
    .with_events(|events, _| {
        events.listen(|event: Event<ConversionCompleted>| async move {
            println!("{}: {} -> {}", event.media.id, event.conversion.name, event.path);
        });
    })
    .create();
```
