//! Tauri side of the Extension seam (ADR 0005): a test-only Extension, never
//! shipped, contributes a command to the app builder next to the core's.

use spectra_core::Spectra;
use spectra_core::extension::{Extension, Migration};
use spectra_lib::{AppExtension, CommandResult, Core, SpectraApp, command_set};
use tauri::State;
use tauri::test::{
    INVOKE_KEY, MockRuntime, get_ipc_response, mock_builder, mock_context, noop_assets,
};
use tauri::webview::InvokeRequest;

struct Notes;

impl Extension for Notes {
    fn id(&self) -> &'static str {
        "notes"
    }

    fn migrations(&self) -> &'static [Migration] {
        &[Migration {
            version: 1,
            name: "notes",
            sql: "CREATE TABLE notes_entries (body TEXT NOT NULL);",
        }]
    }
}

/// Reads the core through the facade and writes the Extension's own table.
#[tauri::command]
fn notes_snapshot_accounts(core: State<'_, Core>) -> CommandResult<i64> {
    core.with_mut(|spectra| {
        let names: Vec<String> = spectra
            .list_accounts()?
            .into_iter()
            .map(|a| a.name)
            .collect();
        spectra.extension_db("notes", |db| {
            for name in &names {
                db.execute("INSERT INTO notes_entries (body) VALUES (?1)", [name])?;
            }
            Ok(db.query_row("SELECT COUNT(*) FROM notes_entries", [], |r| r.get(0))?)
        })
    })
}

fn app(extensions: Vec<AppExtension<MockRuntime>>) -> tauri::App<MockRuntime> {
    let mut app = SpectraApp::new()
        .open_with(|_app, extensions| Ok(Spectra::open_in_memory_with(extensions)?));
    for extension in extensions {
        app = app.extension(extension);
    }
    let mut app = app
        .configure(mock_builder())
        .build(mock_context(noop_assets()))
        .unwrap();
    // Setup (opening the facade) runs on the first event-loop iteration.
    #[allow(deprecated)]
    app.run_iteration(|_, _| {});
    app
}

fn invoke(
    webview: &tauri::WebviewWindow<MockRuntime>,
    cmd: &str,
    body: serde_json::Value,
) -> Result<serde_json::Value, serde_json::Value> {
    get_ipc_response(
        webview,
        InvokeRequest {
            cmd: cmd.into(),
            callback: tauri::ipc::CallbackFn(0),
            error: tauri::ipc::CallbackFn(1),
            url: "tauri://localhost".parse().unwrap(),
            body: tauri::ipc::InvokeBody::Json(body),
            headers: Default::default(),
            invoke_key: INVOKE_KEY.to_string(),
        },
    )
    .map(|b| b.deserialize::<serde_json::Value>().unwrap())
}

#[test]
fn an_extension_contributes_commands_next_to_the_core() {
    let app = app(vec![
        AppExtension::new(Notes).commands(command_set![notes_snapshot_accounts]),
    ]);
    let webview = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();

    invoke(
        &webview,
        "create_account",
        serde_json::json!({ "name": "DEGIRO" }),
    )
    .unwrap();
    let count = invoke(&webview, "notes_snapshot_accounts", serde_json::json!({}));

    assert_eq!(count, Ok(serde_json::json!(1)));
}

#[test]
fn without_extensions_their_commands_do_not_exist() {
    let app = app(vec![]);
    let webview = tauri::WebviewWindowBuilder::new(&app, "main", Default::default())
        .build()
        .unwrap();

    assert!(invoke(&webview, "notes_snapshot_accounts", serde_json::json!({})).is_err());
    assert!(invoke(&webview, "list_accounts", serde_json::json!({})).is_ok());
}

#[test]
#[should_panic(expected = "list_accounts")]
fn an_extension_cannot_shadow_a_core_command() {
    #[tauri::command]
    fn list_accounts() -> CommandResult<i64> {
        Ok(0)
    }

    app(vec![
        AppExtension::new(Notes).commands(command_set![list_accounts]),
    ]);
}
