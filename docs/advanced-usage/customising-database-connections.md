---
title: Customising database connections
weight: 13
---

- Configure `config.database.default` and `config.database.add_connection` before creating the application. `MediaRecord` uses that default connection; run package migrations there.
- Keep owner and media changes on the same connection when they must share a transaction.
- Establish the application's tenant connection context before using the library. The package does not choose tenants from owner metadata. Qualify cross-database behavior separately; integration tests cover SQLite only.
