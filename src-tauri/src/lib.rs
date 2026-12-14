mod commands;
mod extension;
mod updates;

use spectra_core::Spectra;
use tauri::webview::PageLoadEvent;
use tauri::{Manager, Runtime};
use tauri_plugin_log::{Target, TargetKind};
use tauri_plugin_opener::OpenerExt;

pub use commands::{CommandError, CommandResult, Core};
pub use extension::{AppExtension, CommandSet};

/// File name of the database inside the app-data directory.
const DATABASE_FILE: &str = "spectra.db";

/// Opens http(s), mailto and tel links in the system browser instead of the webview.
fn external_navigation_plugin<R: tauri::Runtime>() -> tauri::plugin::TauriPlugin<R> {
    tauri::plugin::Builder::<R>::new("external-navigation")
        .on_navigation(|webview, url| {
            let is_internal_host = matches!(
                url.host_str(),
                Some("localhost") | Some("127.0.0.1") | Some("tauri.localhost") | Some("::1")
            );

            let is_internal = url.scheme() == "tauri" || is_internal_host;

            if is_internal {
                return true;
            }

            let is_external_link = matches!(url.scheme(), "http" | "https" | "mailto" | "tel");

            if is_external_link {
                log::info!("opening external link in system browser: {}", url);
                let _ = webview.opener().open_url(url.as_str(), None::<&str>);
                return false;
            }

            true
        })
        .build()
}

/// Opens the facade with the given Extensions registered.
type Opener<R> = Box<
    dyn FnOnce(
            &tauri::App<R>,
            Vec<Box<dyn spectra_core::Extension>>,
        ) -> Result<Spectra, Box<dyn std::error::Error>>
        + Send,
>;

/// Opens (creating if needed) the database in the app-data directory.
fn open_in_app_data<R: Runtime>(
    app: &tauri::App<R>,
    extensions: Vec<Box<dyn spectra_core::Extension>>,
) -> Result<Spectra, Box<dyn std::error::Error>> {
    let dir = app.path().app_data_dir()?;
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(DATABASE_FILE);
    log::info!("opening database at {}", path.display());
    Ok(Spectra::open_with(path, extensions)?)
}

/// Composes the app: the core's commands and state plus any Extensions
/// (ADR 0005). The open-source build ([`run`]) registers none; a separate
/// repository builds its own binary with `SpectraApp::new().extension(..).run()`.
/// See `docs/extensions.md`.
pub struct SpectraApp<R: Runtime> {
    extensions: Vec<AppExtension<R>>,
    /// App-only commands, such as the update commands [`run`](Self::run) adds.
    app_commands: Vec<CommandSet<R>>,
    open: Opener<R>,
}

impl<R: Runtime> Default for SpectraApp<R> {
    fn default() -> Self {
        Self::new()
    }
}

impl<R: Runtime> SpectraApp<R> {
    pub fn new() -> Self {
        Self {
            extensions: Vec::new(),
            app_commands: Vec::new(),
            open: Box::new(open_in_app_data),
        }
    }

    /// Registers an Extension: its migrations run when the facade opens, its
    /// commands join the invoke handler.
    pub fn extension(mut self, extension: AppExtension<R>) -> Self {
        self.extensions.push(extension);
        self
    }

    /// Replaces how the facade is opened (default: `spectra.db` in the
    /// app-data directory). `open` must pass the Extensions on to
    /// [`Spectra::open_with`] or [`Spectra::open_in_memory_with`].
    pub fn open_with(
        mut self,
        open: impl FnOnce(
            &tauri::App<R>,
            Vec<Box<dyn spectra_core::Extension>>,
        ) -> Result<Spectra, Box<dyn std::error::Error>>
        + Send
        + 'static,
    ) -> Self {
        self.open = Box::new(open);
        self
    }

    /// Adds the facade state and every command (core and Extensions) to
    /// `builder`. Plugins, window setup and the context stay with the caller.
    ///
    /// # Panics
    ///
    /// When two command sets register the same command name.
    pub fn configure(self, builder: tauri::Builder<R>) -> tauri::Builder<R> {
        let mut core_extensions = Vec::new();
        let mut sets = vec![commands::core_commands()];
        sets.extend(self.app_commands);
        for extension in self.extensions {
            core_extensions.push(extension.core);
            sets.extend(extension.commands);
        }
        let open = self.open;
        builder
            .invoke_handler(extension::combine(sets))
            .setup(move |app| {
                let mut spectra = open(app, core_extensions)?;
                commands::configure_providers(&mut spectra);
                app.manage(Core::new(spectra));
                Ok(())
            })
    }
}

impl SpectraApp<tauri::Wry> {
    /// Runs the desktop app with the standard plugins and the updater.
    pub fn run(mut self) {
        self.app_commands.push(updates::commands());
        let builder = tauri::Builder::default()
            .plugin(
                tauri_plugin_log::Builder::new()
                    // The plugin defaults to Trace for every crate, and the
                    // HTTP stack logs each request URL at Debug: keep the
                    // log to the app's own events, never request details.
                    .level(log::LevelFilter::Info)
                    .level_for("ureq", log::LevelFilter::Warn)
                    .level_for("ureq_proto", log::LevelFilter::Warn)
                    .level_for("rustls", log::LevelFilter::Warn)
                    .targets([
                        Target::new(TargetKind::Stdout),
                        Target::new(TargetKind::LogDir { file_name: None }),
                        Target::new(TargetKind::Webview),
                    ])
                    .build(),
            )
            .plugin(tauri_plugin_opener::init())
            .plugin(tauri_plugin_dialog::init())
            .plugin(tauri_plugin_updater::Builder::new().build())
            .manage(updates::PendingUpdate::default())
            .plugin(external_navigation_plugin());
        self.configure(builder)
            .on_page_load(|webview, payload| {
                if webview.label() == "main" && matches!(payload.event(), PageLoadEvent::Finished) {
                    log::info!("main webview finished loading");
                    let _ = webview.window().show();
                }
            })
            .run(tauri::generate_context!())
            .expect("error while running tauri application");
    }
}

/// The open-source app: core only, no Extensions.
#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    SpectraApp::new().run();
}
