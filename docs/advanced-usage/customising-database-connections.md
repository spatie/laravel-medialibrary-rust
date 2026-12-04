---
title: Customising database connections
weight: 13
---

## Media model connection

By default, `MediaRecord` uses your application's default database connection. To store media on another database, set `config.database.default` and register the connection with `config.database.add_connection` before you create the application. Run the package migrations on that connection.

Unlike in PHP, you can't give a media model its own connection. `use_media_model` and `use_php_media_model` return an error when the model declares a connection, because package transactions must stay on the default connection.

## Parent model connection

When owner changes and media changes must share a transaction, keep them on the same connection.

For multi-tenant apps, establish your tenant connection context before you use the library. The package does not pick a tenant from owner metadata. Test cross-database setups yourself, because the integration tests only cover SQLite.
