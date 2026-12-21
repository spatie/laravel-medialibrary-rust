# Changelog

All notable changes to `spatie-laravel-medialibrary` will be documented in this file.

## 0.1.14 - 2026-12-21

- Add a per-library `DiskProvider` for runtime disks and folders, with pinned storage identities and async file responses and mail attachments. Existing media keep their saved disk names, including in PHP media tables.
- A conversion or responsive images generation applies its result to the media row as it is when it ends, read again with a row lock, instead of writing back the row it read before the image work. On the PHP layout, two conversions of one media on different workers keep both flags, and a reorder, name or custom properties changed during a conversion stay. On the native layout, these no longer fail with `Error::Conflict`.
- A conversion of media renamed, moved to another disk or given new manipulations meanwhile leaves the row unchanged and fails with `Error::Conflict`, so its retry converts the media as it is now. A conversion of media deleted meanwhile removes its file and ends without an error. Stale-output cleanup resolves runtime disks through the same provider.
- `set_new_order` and `save` read each media with the same row lock.
- Add `Repository::find_for_update`. It defaults to `find`, so custom repositories keep working, without the row lock. The built-in repositories lock through your `media_query`: on PostgreSQL, it can't use `DISTINCT`, aggregates or an outer join.
- Thanks to Keith Gulbro (@keithgulbro) for #49 and Michiel Kempen (@michielkempen) for #50.

## 0.1.13 - 2026-12-18

- Require Package Tools 0.1.10 so nested providers retain Media Library alongside other packages.
- `service_provider()` now returns `Package<Config>`; migration opt-outs remain available.

## 0.1.12 - 2026-12-17

- Support Laravel Rust 0.4 migrations through Package Tools 0.1.9 while retaining Laravel Rust 0.3 support.
- Heap-allocate temporary-upload transaction futures to avoid overflowing standard thread stacks on Laravel Rust 0.4.
- Upgrade remote downloads to reqwest 0.13 and refresh dependencies.
- Test Laravel Rust 0.3, 0.4, and the latest release. Thanks to Mohamed Elkmeshi (@MElkmeshi) for #46.

## 0.1.11 - 2026-12-16

- Update spatie-image to 1.0.1. Nested `Error::ImageProcessing` errors now expose typed image validation variants, such as `InvalidQuality`, instead of `InvalidArgument`.
- Add temporary signed URLs for responsive images with `get_temporary_srcset`, including configurable expiry and a custom URL generator hook. See [#43](https://github.com/spatie/laravel-medialibrary-rust/pull/43).
- Add `copy_with_conversions` to reuse existing conversions and eligible responsive images without processing them again. Missing or incompatible conversions regenerate normally, and ordinary copying stays unchanged. See [#44](https://github.com/spatie/laravel-medialibrary-rust/pull/44).

## 0.1.10 - 2026-12-15

- Update the bundled executable's locked ecdsa dependency to 0.17.1 to address RUSTSEC-2026-0675.

## 0.1.9 - 2026-12-14

- Remove invisible Unicode characters (`\p{C}`), such as right-to-left overrides and zero-width spaces, from the file names of new originals, as PHP's default sanitizer does. Before, `photo\u{202E}gpj.txt` was stored as is and displayed as `phototxt.jpg`.
- Thanks to Ali Qassim (@AliQassim2) for #38.

## 0.1.8 - 2026-12-09

- Support Laravel Rust 0.3 and require Package Tools 0.1.8 for its unified database migrations.
- Keep unchanged PHP media rows writable with the new database driver's affected-row counts.
- Update yanked lockfile dependencies.
- Thanks to Mohamed Elkmeshi (@MElkmeshi) for the Laravel Rust 0.3 support.

## 0.1.7

- Read empty PHP-table `manipulations`, `custom_properties`, `generated_conversions` and `responsive_images` (`[]`) as empty objects, so `copy_to`, `move_media` and custom property changes work on rows with no custom properties written by PHP or by 0.1.6. They are still written as `[]`.
- Verify copying, moving and saving custom properties on PHP-written rows through both runtimes. Thanks to Mohamed Elkmeshi (@MElkmeshi) for #35.

## 0.1.6

- Add `get_media_for_owners` to load a collection for many owners with one query per owner type, and an overridable `Repository::get_many` that defaults to one `get` per owner.
- Accept `:` in file names and storage keys, as PHP's default sanitizer keeps it, so rows written by PHP with such names can be read, converted and deleted. Windows still rejects `:`.
- Name and encode `keep_original_image_format` conversions like PHP: `jpeg` and other kept extensions are retained verbatim, and originals outside PHP's kept formats, such as BMP and TIFF, use the conversion's format (`jpg` by default) instead of their own.
- Write empty PHP-table `manipulations`, `custom_properties`, `generated_conversions` and `responsive_images` as `[]`, as PHP's array casts do, instead of `{}`.
- Keep repeated owners consistent for custom repositories using the batch fallback. Thanks to Mohamed Elkmeshi (@MElkmeshi) for #29, #30, #31 and #32.

## 0.1.5

- Register bundled migrations on Laravel Rust 0.1 and 0.2 through Package Tools 0.1.6. Laravel 0.1.0 remains supported.
- Test the newest published Laravel release in CI alongside the oldest supported version.

## 0.1.4

- Share existing PHP medialibrary v11 tables and storage through overridable PHP-column models and repositories, including integer/string morph keys and nullable legacy fields.
- Read and write PHP original/conversion paths, boolean conversion flags, responsive filenames and SVG placeholders, nested custom properties and persisted manipulation overrides. Preserve extra application columns and unsupported stored manipulations.
- Add opt-in `s3` support for public-read object ACLs on selected disks, including originals, conversions, responsive images and renamed files.
- Exercise the actual PHP package and Rust against the same database/files in Linux CI, and verify anonymous public/private access against an S3 emulator.

## 0.1.3

- Add `service_provider().without_migrations()` through Package Tools 0.1.5. Keep commands, assets and services while leaving all bundled schema changes to the application; auto-registration remains enabled by default.
- Document existing schemas and missing auxiliary tables such as `temporary_uploads`. Thanks to MElkmeshi for reporting the collision and contributing the regression scenario in #20.

## 0.1.2

- Serve embedded browser assets through Laravel's native asset routing, with hash-versioned URLs and application overrides in `public/vendor/media-library/`.
- Export upload and discard handlers for application-owned routes and handler-based URL generation.

## 0.1.1

- Stream URL ingestion through a reusable Laravel HTTP client, with native HTTP fakes and tracing, bounded temporary-file storage and a total download timeout.
- Add an async `Downloader::fetch` override while retaining synchronous custom downloaders and stream overrides. Construct the built-in downloader with `HttpDownloader::default()`.
- Let applications select their database backend instead of forcing SQLite.
- Rebuild embedded migrations when migration files are added, changed or renamed.

## 0.1.0

- Add session-bound temporary uploads, replaceable native upload models, validation, attach/sync, pruning and browser upload/collection components.
- Correct Crop and Max resizing, add FillMax, and match fit rounding and canvas positioning in both image processors.
- Preserve public media UUIDs when moving files, including during temporary-upload attachment.
- Rename the Cargo package while keeping the `spatie_medialibrary` library name.
- Register package resources through `service_provider()` and package tools.
- Initial development: media collections, file storage, image conversions, responsive images, downloads and maintenance commands.
