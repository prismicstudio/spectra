//! The updater settings in `tauri.conf.json` that installed apps rely on.

use tauri_plugin_updater::Config;

fn updater_config() -> Config {
    let conf: serde_json::Value = serde_json::from_str(include_str!("../tauri.conf.json")).unwrap();
    serde_json::from_value(conf["plugins"]["updater"].clone()).unwrap()
}

#[test]
fn updates_must_be_signed_for_the_version_they_announce() {
    let config = updater_config();

    assert!(config.require_signed_version);
    assert!(!config.pubkey.is_empty());
    assert_eq!(
        config.endpoints[0].as_str(),
        "https://github.com/prismicstudio/spectra/releases/latest/download/latest.json"
    );
}
