//! Settings: Base Currency, Offline Mode and update checks, persisted in the database.

use spectra_core::{Currency, Error, Settings, Spectra};

fn ccy(code: &str) -> Currency {
    Currency::new(code).unwrap()
}

#[test]
fn defaults_are_euro_online_and_checking_for_updates() {
    let spectra = Spectra::open_in_memory().unwrap();
    assert_eq!(
        spectra.settings().unwrap(),
        Settings {
            base_currency: ccy("EUR"),
            base_currency_chosen: false,
            offline_mode: false,
            update_checks: true,
        }
    );
}

#[test]
fn settings_survive_reopening_the_database() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("spectra.db");
    {
        let spectra = Spectra::open(&path).unwrap();
        spectra.set_base_currency(ccy("USD")).unwrap();
        spectra.set_offline_mode(true).unwrap();
        spectra.set_update_checks(false).unwrap();
    }
    let spectra = Spectra::open(&path).unwrap();
    assert_eq!(
        spectra.settings().unwrap(),
        Settings {
            base_currency: ccy("USD"),
            base_currency_chosen: true,
            offline_mode: true,
            update_checks: false,
        }
    );
}

#[test]
fn the_base_currency_must_have_reference_rates() {
    let spectra = Spectra::open_in_memory().unwrap();
    let error = spectra.set_base_currency(ccy("XYZ")).unwrap_err();
    assert!(matches!(error, Error::Invalid(_)), "{error:?}");
    assert_eq!(spectra.settings().unwrap().base_currency, ccy("EUR"));
    assert!(Settings::BASE_CURRENCIES.contains(&"CHF"));
}

#[test]
fn choosing_the_default_base_currency_still_counts_as_chosen() {
    let spectra = Spectra::open_in_memory().unwrap();

    spectra.set_base_currency(ccy("EUR")).unwrap();

    assert!(spectra.settings().unwrap().base_currency_chosen);
}
