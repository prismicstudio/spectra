use spectra_core::{AccountId, Error, Spectra};

#[test]
fn a_new_workspace_has_no_accounts() {
    let spectra = Spectra::open_in_memory().unwrap();

    assert!(spectra.list_accounts().unwrap().is_empty());
}

#[test]
fn created_accounts_are_listed_by_name() {
    let spectra = Spectra::open_in_memory().unwrap();

    let degiro = spectra.create_account("DEGIRO").unwrap();
    let broker = spectra.create_account("Another broker").unwrap();

    assert_eq!(degiro.name, "DEGIRO");
    assert_eq!(spectra.list_accounts().unwrap(), vec![broker, degiro]);
}

#[test]
fn account_names_are_trimmed_and_must_not_be_blank() {
    let spectra = Spectra::open_in_memory().unwrap();

    assert_eq!(spectra.create_account("  DEGIRO ").unwrap().name, "DEGIRO");
    assert!(matches!(
        spectra.create_account("   "),
        Err(Error::Invalid(_))
    ));
    assert_eq!(spectra.list_accounts().unwrap().len(), 1);
}

#[test]
fn account_names_are_unique_ignoring_case() {
    let spectra = Spectra::open_in_memory().unwrap();
    spectra.create_account("DEGIRO").unwrap();

    assert!(matches!(
        spectra.create_account("degiro"),
        Err(Error::Conflict(_))
    ));
}

#[test]
fn renaming_an_account_keeps_its_identity() {
    let spectra = Spectra::open_in_memory().unwrap();
    let account = spectra.create_account("DEGIRO").unwrap();

    let renamed = spectra
        .rename_account(account.id, " DEGIRO Basic ")
        .unwrap();

    assert_eq!(renamed.id, account.id);
    assert_eq!(renamed.name, "DEGIRO Basic");
    assert_eq!(spectra.list_accounts().unwrap(), vec![renamed]);
}

#[test]
fn renaming_follows_the_same_name_rules_as_creating() {
    let spectra = Spectra::open_in_memory().unwrap();
    let degiro = spectra.create_account("DEGIRO").unwrap();
    spectra.create_account("Other").unwrap();

    assert!(matches!(
        spectra.rename_account(degiro.id, ""),
        Err(Error::Invalid(_))
    ));
    assert!(matches!(
        spectra.rename_account(degiro.id, "OTHER"),
        Err(Error::Conflict(_))
    ));
    assert_eq!(
        spectra.rename_account(degiro.id, "degiro").unwrap().name,
        "degiro"
    );
}

#[test]
fn renaming_an_unknown_account_is_not_found() {
    let spectra = Spectra::open_in_memory().unwrap();

    assert!(matches!(
        spectra.rename_account(AccountId(42), "DEGIRO"),
        Err(Error::NotFound(_))
    ));
}
