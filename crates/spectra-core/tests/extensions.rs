//! The Extension seam (ADR 0005), proven with a test-only Extension that is
//! never shipped: it owns a namespaced table and reads the core through the
//! facade's public API.

use spectra_core::extension::{Extension, Migration};
use spectra_core::{Error, Spectra};

/// Test-only Extension: keeps notes per Account in its own `notes_*` table.
struct Notes;

const NOTES_MIGRATIONS: &[Migration] = &[Migration {
    version: 1,
    name: "notes",
    sql: "CREATE TABLE notes_entries (account_id INTEGER NOT NULL, body TEXT NOT NULL);",
}];

impl Extension for Notes {
    fn id(&self) -> &'static str {
        "notes"
    }

    fn migrations(&self) -> &'static [Migration] {
        NOTES_MIGRATIONS
    }
}

fn notes(spectra: &mut Spectra) -> Vec<String> {
    spectra
        .extension_db("notes", |db| {
            let mut stmt = db.prepare("SELECT body FROM notes_entries ORDER BY rowid")?;
            let rows = stmt.query_map([], |row| row.get(0))?;
            Ok(rows.collect::<Result<Vec<String>, _>>()?)
        })
        .unwrap()
}

fn add_note(spectra: &mut Spectra, account_id: i64, body: &str) {
    spectra
        .extension_db("notes", |db| {
            db.execute(
                "INSERT INTO notes_entries (account_id, body) VALUES (?1, ?2)",
                (account_id, body),
            )?;
            Ok(())
        })
        .unwrap();
}

#[test]
fn an_extensions_migrations_are_applied_after_the_core_schema() {
    let mut spectra = Spectra::open_in_memory_with(vec![Box::new(Notes)]).unwrap();

    add_note(&mut spectra, 1, "first");

    assert_eq!(notes(&mut spectra), ["first"]);
}

#[test]
fn an_extension_reads_the_core_through_the_facade() {
    let mut spectra = Spectra::open_in_memory_with(vec![Box::new(Notes)]).unwrap();
    spectra.create_account("DEGIRO").unwrap();
    spectra.create_account("DEGIRO 2").unwrap();

    for account in spectra.list_accounts().unwrap() {
        add_note(
            &mut spectra,
            account.id.0,
            &format!("about {}", account.name),
        );
    }

    assert_eq!(notes(&mut spectra), ["about DEGIRO", "about DEGIRO 2"]);
}

#[test]
fn reopening_applies_an_extensions_migrations_only_once() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("spectra.db");
    let mut first = Spectra::open_with(&path, vec![Box::new(Notes)]).unwrap();
    add_note(&mut first, 1, "kept");
    drop(first);

    let mut second = Spectra::open_with(&path, vec![Box::new(Notes)]).unwrap();

    assert_eq!(notes(&mut second), ["kept"]);
}

#[test]
fn an_extensions_sql_cannot_touch_core_tables() {
    let mut spectra = Spectra::open_in_memory_with(vec![Box::new(Notes)]).unwrap();
    spectra.create_account("DEGIRO").unwrap();

    let write = spectra.extension_db("notes", |db| {
        db.execute("DELETE FROM accounts", [])?;
        Ok(())
    });
    let read = spectra.extension_db("notes", |db| {
        Ok(db.query_row("SELECT COUNT(*) FROM accounts", [], |row| {
            row.get::<_, i64>(0)
        })?)
    });

    assert!(matches!(write, Err(Error::Invalid(_))), "{write:?}");
    assert!(matches!(read, Err(Error::Invalid(_))), "{read:?}");
    assert_eq!(spectra.list_accounts().unwrap().len(), 1);
}

#[test]
fn the_core_is_unrestricted_again_after_extension_sql() {
    let mut spectra = Spectra::open_in_memory_with(vec![Box::new(Notes)]).unwrap();
    let _ = spectra.extension_db("notes", |db| {
        db.execute("DELETE FROM accounts", [])?;
        Ok(())
    });

    spectra.create_account("DEGIRO").unwrap();

    assert_eq!(spectra.list_accounts().unwrap().len(), 1);
}

struct Rogue(&'static str, &'static [Migration]);

impl Extension for Rogue {
    fn id(&self) -> &'static str {
        self.0
    }

    fn migrations(&self) -> &'static [Migration] {
        self.1
    }
}

#[test]
fn an_extension_migration_outside_its_namespace_is_rejected() {
    const UNPREFIXED: &[Migration] = &[Migration {
        version: 1,
        name: "unprefixed",
        sql: "CREATE TABLE forecasts (id INTEGER PRIMARY KEY);",
    }];
    const ALTERS_CORE: &[Migration] = &[Migration {
        version: 1,
        name: "alters_core",
        sql: "ALTER TABLE accounts ADD COLUMN rogue_flag INTEGER;",
    }];

    for migrations in [UNPREFIXED, ALTERS_CORE] {
        let opened = Spectra::open_in_memory_with(vec![Box::new(Rogue("rogue", migrations))]);
        assert!(
            matches!(opened, Err(Error::Invalid(_))),
            "{:?}",
            opened.err()
        );
    }
}

#[test]
fn extension_ids_must_be_well_formed_and_unique() {
    for ids in [
        vec!["core"],
        vec!["Bad-Id"],
        vec!["_x"],
        vec!["notes", "notes"],
    ] {
        let extensions: Vec<Box<dyn Extension>> = ids
            .iter()
            .map(|id| Box::new(Rogue(id, &[])) as Box<dyn Extension>)
            .collect();
        let opened = Spectra::open_in_memory_with(extensions);
        assert!(matches!(opened, Err(Error::Invalid(_))), "{ids:?}");
    }
}

#[test]
fn only_registered_extensions_get_database_access() {
    let mut spectra = Spectra::open_in_memory().unwrap();

    let result = spectra.extension_db("notes", |_| Ok(()));

    assert!(matches!(result, Err(Error::NotFound(_))));
}

#[test]
fn restoring_a_backup_made_without_the_extension_adds_its_schema() {
    let dir = tempfile::tempdir().unwrap();
    let backup = dir.path().join("backup.db");
    Spectra::open_in_memory()
        .unwrap()
        .backup_to(&backup)
        .unwrap();
    let mut spectra =
        Spectra::open_with(dir.path().join("spectra.db"), vec![Box::new(Notes)]).unwrap();

    spectra.restore_from(&backup).unwrap();
    add_note(&mut spectra, 1, "after restore");

    assert_eq!(notes(&mut spectra), ["after restore"]);
}
