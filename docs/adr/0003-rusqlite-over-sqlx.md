# rusqlite over SQLx

Persistence uses rusqlite (bundled SQLite, synchronous) with embedded migrations. A single-user local database gains nothing from SQLx's async pool, and SQLx's compile-time checked queries need a live database or prepared offline metadata at build time, which raises the bar for open-source contributors.
