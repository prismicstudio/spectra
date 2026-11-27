//! The Extension seam (ADR 0005).
//!
//! An [`Extension`] is a separately built feature module compiled into an app
//! that depends on this crate. It brings its own schema, recorded under its own
//! namespace in `schema_migrations` and applied after the core's, and reads the
//! core only through the [`Spectra`] facade's public API. Its tables are named
//! `<id>_*`; the database refuses anything else while Extension SQL runs (see
//! [`Spectra::extension_db`]). The open-source app registers no Extensions.
//!
//! `docs/extensions.md` describes this contract.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use rusqlite::Connection;
use rusqlite::hooks::{AuthAction, AuthContext, Authorization};

pub use crate::migrations::Migration;
use crate::migrations::{self, CORE_NAMESPACE};
use crate::{Error, Result, Spectra};

/// A feature module plugged into the core at compile time.
pub trait Extension: Send + Sync {
    /// Stable identifier: lowercase ASCII letters, digits and `_`, starting
    /// with a letter. It is the migration namespace and the table prefix
    /// (`<id>_`), so it must never change once shipped.
    fn id(&self) -> &'static str;

    /// The Extension's schema, in order. Same rules as the core's: append
    /// only, never edit a shipped migration. Every object it creates must be
    /// named `<id>_*`.
    fn migrations(&self) -> &'static [Migration] {
        &[]
    }
}

/// Checks every Extension's id before anything touches the database.
pub(crate) fn validate(extensions: &[Box<dyn Extension>]) -> Result<()> {
    let mut seen = std::collections::HashSet::new();
    for extension in extensions {
        let id = extension.id();
        let well_formed = id.starts_with(|c: char| c.is_ascii_lowercase())
            && id
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_');
        if !well_formed {
            return Err(Error::Invalid(format!(
                "Extension id \"{id}\" must be lowercase letters, digits and _, starting with a letter"
            )));
        }
        if id == CORE_NAMESPACE {
            return Err(Error::Invalid(format!(
                "Extension id \"{id}\" is reserved for the core"
            )));
        }
        if !seen.insert(id) {
            return Err(Error::Invalid(format!(
                "two Extensions registered with id \"{id}\""
            )));
        }
    }
    Ok(())
}

/// Applies every Extension's pending migrations, each confined to its own
/// tables.
pub(crate) fn migrate(conn: &mut Connection, extensions: &[Box<dyn Extension>]) -> Result<()> {
    for extension in extensions {
        let id = extension.id();
        let scope = Scope::new(id);
        install(conn, &scope)?;
        let applied = migrations::apply_with(conn, id, extension.migrations(), |tx, sql| {
            scope.enforcing(|| Ok(tx.execute_batch(sql)?))
        });
        conn.authorizer(None::<fn(AuthContext<'_>) -> Authorization>)?;
        applied.map_err(|e| confined(id, e))?;
    }
    Ok(())
}

impl Spectra {
    /// Runs `f` on the database as Extension `id`: it may read and write only
    /// its own `<id>_*` tables. Everything else (Accounts, Transactions,
    /// Holdings, ...) is read through the facade's public operations.
    pub fn extension_db<T>(
        &mut self,
        id: &str,
        f: impl FnOnce(&Connection) -> Result<T>,
    ) -> Result<T> {
        if !self.extensions.iter().any(|e| e.id() == id) {
            return Err(Error::NotFound("Extension"));
        }
        let scope = Scope::new(id);
        // Statements cached before the scope was installed were never checked.
        self.conn.flush_prepared_statement_cache();
        install(&mut self.conn, &scope)?;
        let result = scope.enforcing(|| f(&self.conn));
        self.conn.flush_prepared_statement_cache();
        self.conn
            .authorizer(None::<fn(AuthContext<'_>) -> Authorization>)?;
        result.map_err(|e| confined(id, e))
    }
}

fn install(conn: &mut Connection, scope: &Scope) -> Result<()> {
    let prefix = scope.prefix.clone();
    let enforcing = scope.enforcing.clone();
    conn.authorizer(Some(move |ctx: AuthContext<'_>| {
        if !enforcing.load(Ordering::SeqCst) || allowed(&prefix, &ctx.action) {
            Authorization::Allow
        } else {
            Authorization::Deny
        }
    }))?;
    Ok(())
}

/// Turns SQLite's bare "not authorized" into an explanation.
fn confined(id: &str, error: Error) -> Error {
    match error {
        Error::Database(rusqlite::Error::SqliteFailure(e, _))
            if e.code == rusqlite::ErrorCode::AuthorizationForStatementDenied =>
        {
            Error::Invalid(format!(
                "Extension \"{id}\" may only use tables named {id}_*; read the core through the Spectra API"
            ))
        }
        other => other,
    }
}

/// Whether Extension SQL scoped to `prefix` may perform `action`.
fn allowed(prefix: &str, action: &AuthAction<'_>) -> bool {
    use AuthAction::*;
    let own = |name: &str| name.starts_with(prefix);
    // SQLite maintains its own catalogue (and AUTOINCREMENT counters) on
    // behalf of the statement being authorised.
    let own_or_internal = |name: &str| own(name) || name.starts_with("sqlite_");
    match action {
        CreateTable { table_name }
        | CreateTempTable { table_name }
        | DropTable { table_name }
        | DropTempTable { table_name }
        | AlterTable { table_name, .. }
        | Analyze { table_name } => own(table_name),
        CreateView { view_name }
        | CreateTempView { view_name }
        | DropView { view_name }
        | DropTempView { view_name } => own(view_name),
        CreateIndex {
            index_name,
            table_name,
        }
        | CreateTempIndex {
            index_name,
            table_name,
        }
        | DropIndex {
            index_name,
            table_name,
        }
        | DropTempIndex {
            index_name,
            table_name,
        }
        | CreateTrigger {
            trigger_name: index_name,
            table_name,
        }
        | CreateTempTrigger {
            trigger_name: index_name,
            table_name,
        }
        | DropTrigger {
            trigger_name: index_name,
            table_name,
        }
        | DropTempTrigger {
            trigger_name: index_name,
            table_name,
        } => own(index_name) && own(table_name),
        Read { table_name, .. }
        | Insert { table_name }
        | Update { table_name, .. }
        | Delete { table_name } => own_or_internal(table_name),
        Select | Function { .. } | Recursive | Transaction { .. } | Savepoint { .. } => true,
        _ => false,
    }
}

struct Scope {
    prefix: String,
    enforcing: Arc<AtomicBool>,
}

impl Scope {
    fn new(id: &str) -> Self {
        Self {
            prefix: format!("{id}_"),
            enforcing: Arc::default(),
        }
    }

    fn enforcing<T>(&self, run: impl FnOnce() -> T) -> T {
        self.enforcing.store(true, Ordering::SeqCst);
        let result = run();
        self.enforcing.store(false, Ordering::SeqCst);
        result
    }
}
