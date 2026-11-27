use spectra_core::Spectra;

#[test]
fn a_database_file_keeps_its_data_when_reopened() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("spectra.db");

    let account = Spectra::open(&path)
        .unwrap()
        .create_account("DEGIRO")
        .unwrap();

    // Reopening runs the migrations again; already-applied ones must be skipped.
    let reopened = Spectra::open(&path).unwrap();
    assert_eq!(reopened.list_accounts().unwrap(), vec![account]);
    drop(reopened);

    assert_eq!(
        Spectra::open(&path).unwrap().list_accounts().unwrap().len(),
        1
    );
}
