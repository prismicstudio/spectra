mod commands;

use spectra_core::Spectra;
use tauri::Manager;
use tauri::webview::PageLoadEvent;
use tauri_plugin_log::{Target, TargetKind};
use tauri_plugin_opener::OpenerExt;

use commands::Core;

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

fn open_core(app: &tauri::App) -> Result<Core, Box<dyn std::error::Error>> {
    let dir = app.path().app_data_dir()?;
    std::fs::create_dir_all(&dir)?;
    let path = dir.join(DATABASE_FILE);
    log::info!("opening database at {}", path.display());
    let mut spectra = Spectra::open(path)?;
    commands::configure_providers(&mut spectra)?;
    Ok(Core::new(spectra))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(
            tauri_plugin_log::Builder::new()
                .targets([
                    Target::new(TargetKind::Stdout),
                    Target::new(TargetKind::LogDir { file_name: None }),
                    Target::new(TargetKind::Webview),
                ])
                .build(),
        )
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .plugin(external_navigation_plugin())
        .setup(|app| {
            app.manage(open_core(app)?);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::list_accounts,
            commands::create_account,
            commands::rename_account,
            commands::preview_import,
            commands::commit_import,
            commands::list_imports,
            commands::list_transactions,
            commands::database_path,
            commands::backup_database,
            commands::restore_database,
            commands::delete_all_data,
            commands::delete_import,
            commands::delete_account,
            commands::raw_rows,
            commands::review_list,
            commands::set_override,
            commands::clear_override,
            commands::dividend_summary,
            commands::list_holdings,
            commands::allocation,
            commands::portfolio_summary,
            commands::value_history,
            commands::refresh_market_data,
            commands::holding_detail,
            commands::set_listing_override,
            commands::set_sector,
            commands::list_sectors,
            commands::market_settings,
            commands::set_eodhd_key,
            commands::set_price_provider_order,
            commands::settings,
            commands::set_base_currency,
            commands::set_offline_mode,
        ])
        .on_page_load(|webview, payload| {
            if webview.label() == "main" && matches!(payload.event(), PageLoadEvent::Finished) {
                log::info!("main webview finished loading");
                let _ = webview.window().show();
            }
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}
