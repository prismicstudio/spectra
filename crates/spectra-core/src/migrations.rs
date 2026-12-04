//! Embedded, versioned schema migrations.
//!
//! Every migration belongs to a namespace (`core` for this crate; Extensions get
//! their own) and is applied at most once, recorded in `schema_migrations`.
//! Add a new migration by appending to [`CORE`] with the next version number;
//! never edit or reorder a migration that has shipped.

use rusqlite::{Connection, Transaction, params};

use crate::Result;

/// One schema change, identified by `(namespace, version)`.
pub struct Migration {
    pub version: u32,
    pub name: &'static str,
    pub sql: &'static str,
}

/// Namespace under which the core's own migrations are recorded.
pub const CORE_NAMESPACE: &str = "core";

/// The core schema, in order.
pub const CORE: &[Migration] = &[
    Migration {
        version: 1,
        name: "accounts",
        sql: include_str!("../migrations/0001_accounts.sql"),
    },
    Migration {
        version: 2,
        name: "imports",
        sql: include_str!("../migrations/0002_imports.sql"),
    },
    Migration {
        version: 3,
        name: "overrides",
        sql: include_str!("../migrations/0003_overrides.sql"),
    },
    Migration {
        version: 4,
        name: "market_data",
        sql: include_str!("../migrations/0004_market_data.sql"),
    },
    Migration {
        version: 5,
        name: "instrument_tags",
        sql: include_str!("../migrations/0005_instrument_tags.sql"),
    },
    Migration {
        version: 6,
        name: "settings",
        sql: include_str!("../migrations/0006_settings.sql"),
    },
    Migration {
        version: 7,
        name: "fx_rates",
        sql: include_str!("../migrations/0007_fx_rates.sql"),
    },
    Migration {
        version: 8,
        name: "split_adjusted_prices",
        sql: include_str!("../migrations/0008_split_adjusted_prices.sql"),
    },
    Migration {
        version: 9,
        name: "account_broker",
        sql: include_str!("../migrations/0009_account_broker.sql"),
    },
    Migration {
        version: 10,
        name: "listing_closes_from",
        sql: include_str!("../migrations/0010_listing_closes_from.sql"),
    },
    Migration {
        version: 11,
        name: "listing_closes_to",
        sql: include_str!("../migrations/0011_listing_closes_to.sql"),
    },
];

/// Applies every migration of `namespace` that has not been applied yet.
/// Each migration runs in its own transaction, so a failure leaves the
/// database at the last good version.
pub fn apply(conn: &mut Connection, namespace: &str, migrations: &[Migration]) -> Result<()> {
    apply_with(conn, namespace, migrations, |tx, sql| {
        Ok(tx.execute_batch(sql)?)
    })
}

/// [`apply`], running each migration's SQL through `run` (used to confine an
/// Extension's SQL to its own tables).
pub(crate) fn apply_with(
    conn: &mut Connection,
    namespace: &str,
    migrations: &[Migration],
    run: impl Fn(&Transaction<'_>, &str) -> Result<()>,
) -> Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS schema_migrations (
            namespace  TEXT    NOT NULL,
            version    INTEGER NOT NULL,
            name       TEXT    NOT NULL,
            applied_at TEXT    NOT NULL DEFAULT CURRENT_TIMESTAMP,
            PRIMARY KEY (namespace, version)
        );",
    )?;

    for migration in migrations {
        let tx = conn.transaction()?;
        let applied: bool = tx.query_row(
            "SELECT EXISTS(SELECT 1 FROM schema_migrations WHERE namespace = ?1 AND version = ?2)",
            params![namespace, migration.version],
            |row| row.get(0),
        )?;
        if applied {
            continue;
        }
        log::info!(
            "applying migration {namespace}/{:04}_{}",
            migration.version,
            migration.name
        );
        run(&tx, migration.sql)?;
        tx.execute(
            "INSERT INTO schema_migrations (namespace, version, name) VALUES (?1, ?2, ?3)",
            params![namespace, migration.version, migration.name],
        )?;
        tx.commit()?;
    }
    Ok(())
}
