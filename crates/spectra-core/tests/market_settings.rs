//! The user's EODHD key and price-provider order, through the facade with
//! the real providers over a recorded HTTP client routed by host.

mod common;

use std::sync::{Arc, Mutex};

use common::*;
use spectra_core::market::{
    HttpClient, HttpRequest, HttpResponse, PriceProviderOrder, RefreshReport, RefreshRequest,
    TransportError,
};
use spectra_core::{AccountId, HoldingQuery, NaiveDate, Spectra};

const ACME: &str = "NL0000000016";
const OPENFIGI_ACME: &str = r#"[{"data":[{"figi":"BBG000000001","name":"ACME HOLDING NV","ticker":"ACME","exchCode":"NA","securityType":"Common Stock","marketSector":"Equity"}]}]"#;
const YAHOO_ACME: &str = r#"{"chart":{"result":[{"meta":{"currency":"EUR","gmtoffset":3600},
    "timestamp":[1795593600],"indicators":{"quote":[{"close":[50.5]}]}}],"error":null}}"#;
const EODHD_ACME: &str = include_str!("fixtures/market/eodhd/eod-iwda-as.json");
const EODHD_UNAUTHENTICATED: &str = include_str!("fixtures/market/eodhd/eod-401.txt");

/// Answers each provider's host with a fixed response; records every URL.
struct Router {
    eodhd_status: u16,
    eodhd_body: &'static str,
    urls: Mutex<Vec<String>>,
}

impl Router {
    fn new(eodhd_status: u16, eodhd_body: &'static str) -> Arc<Self> {
        Arc::new(Self {
            eodhd_status,
            eodhd_body,
            urls: Mutex::default(),
        })
    }

    fn eodhd_calls(&self) -> Vec<String> {
        self.urls
            .lock()
            .unwrap()
            .iter()
            .filter(|u| u.contains("eodhd.com"))
            .cloned()
            .collect()
    }
}

impl HttpClient for Router {
    fn send(&self, request: HttpRequest) -> Result<HttpResponse, TransportError> {
        self.urls.lock().unwrap().push(request.url.clone());
        let (status, body) = if request.url.contains("openfigi.com") {
            (200, OPENFIGI_ACME)
        } else if request.url.contains("yahoo.com") {
            (200, YAHOO_ACME)
        } else if request.url.contains("eodhd.com") {
            (self.eodhd_status, self.eodhd_body)
        } else {
            return Err(TransportError(format!("unexpected host: {}", request.url)));
        };
        Ok(HttpResponse {
            status,
            headers: Vec::new(),
            body: body.as_bytes().to_vec(),
        })
    }
}

fn date(text: &str) -> NaiveDate {
    text.parse().unwrap()
}

/// A workspace holding ACME (Amsterdam), bought 2026-11-23.
fn world() -> (Spectra, AccountId) {
    let spectra = Spectra::open_in_memory().unwrap();
    let account = spectra.create_account("DEGIRO").unwrap().id;
    let id = "00000000-0000-4000-8000-000000000001";
    spectra
        .commit_import(
            account,
            &nl_export(&[&format!(
                "23-11-2026,10:00,23-11-2026,ACME HOLDING NV,{ACME},\"Koop 10 @ 45,5 EUR\",,EUR,\"-455,00\",EUR,\"0,00\",{id}"
            )]),
        )
        .unwrap();
    (spectra, account)
}

fn refresh(spectra: &Spectra, today: &str) -> RefreshReport {
    spectra
        .refresh_market_data(&RefreshRequest {
            today: date(today),
            force: true,
        })
        .unwrap()
}

fn price_source(spectra: &Spectra) -> String {
    let holdings = spectra.list_holdings(&HoldingQuery::default()).unwrap();
    holdings[0].valuation.as_ref().unwrap().price.source.clone()
}

#[test]
fn without_a_key_eodhd_is_never_called() {
    let (mut spectra, _) = world();
    let http = Router::new(200, EODHD_ACME);
    assert!(!spectra.market_settings().unwrap().has_eodhd_key);

    spectra.configure_providers(http.clone()).unwrap();
    refresh(&spectra, "2026-11-25");

    assert_eq!(price_source(&spectra), "Yahoo");
    assert!(http.eodhd_calls().is_empty());
}

#[test]
fn with_a_key_eodhd_is_tried_first_by_default() {
    let (mut spectra, _) = world();
    let http = Router::new(200, EODHD_ACME);
    spectra.set_eodhd_key(Some("  user-key-123 ")).unwrap();
    let settings = spectra.market_settings().unwrap();
    assert!(settings.has_eodhd_key);
    assert_eq!(settings.price_order, PriceProviderOrder::EodhdFirst);

    spectra.configure_providers(http.clone()).unwrap();
    refresh(&spectra, "2026-11-25");

    assert_eq!(price_source(&spectra), "EODHD");
    let calls = http.eodhd_calls();
    assert_eq!(calls.len(), 1);
    assert!(calls[0].contains("/eod/ACME.AS?api_token=user-key-123&"));
}

#[test]
fn yahoo_first_leaves_eodhd_as_the_fallback() {
    let (mut spectra, _) = world();
    let http = Router::new(200, EODHD_ACME);
    spectra.set_eodhd_key(Some("user-key-123")).unwrap();
    spectra
        .set_price_provider_order(PriceProviderOrder::YahooFirst)
        .unwrap();
    assert_eq!(
        spectra.market_settings().unwrap().price_order,
        PriceProviderOrder::YahooFirst
    );

    spectra.configure_providers(http.clone()).unwrap();
    refresh(&spectra, "2026-11-25");

    assert_eq!(price_source(&spectra), "Yahoo");
    assert!(http.eodhd_calls().is_empty());
}

#[test]
fn a_rejected_key_falls_back_and_disables_eodhd_for_the_session() {
    let (mut spectra, _) = world();
    let http = Router::new(401, EODHD_UNAUTHENTICATED);
    spectra.set_eodhd_key(Some("wrong-key")).unwrap();
    spectra.configure_providers(http.clone()).unwrap();

    let report = refresh(&spectra, "2026-11-25");
    assert_eq!(price_source(&spectra), "Yahoo");
    assert!(report.failures.is_empty(), "{report:#?}");
    assert_eq!(report.disabled_sources, ["EODHD"]);

    let report = refresh(&spectra, "2026-11-26");
    assert_eq!(http.eodhd_calls().len(), 1, "not asked again this session");
    assert_eq!(report.disabled_sources, ["EODHD"]);

    // Entering a key again rebuilds the providers and retries EODHD.
    spectra.set_eodhd_key(Some("right-key")).unwrap();
    let report = refresh(&spectra, "2026-11-27");
    assert_eq!(http.eodhd_calls().len(), 2);
    assert_eq!(report.disabled_sources, ["EODHD"]);
}

#[test]
fn clearing_the_key_stops_eodhd_calls() {
    let (mut spectra, _) = world();
    let http = Router::new(200, EODHD_ACME);
    spectra.configure_providers(http.clone()).unwrap();
    spectra.set_eodhd_key(Some("user-key-123")).unwrap();
    // Takes effect at once: no reconfiguring needed.
    spectra.set_eodhd_key(None).unwrap();
    assert!(!spectra.market_settings().unwrap().has_eodhd_key);

    refresh(&spectra, "2026-11-25");
    assert!(http.eodhd_calls().is_empty());
}

#[test]
fn a_blank_key_is_rejected() {
    let (mut spectra, _) = world();
    assert!(matches!(
        spectra.set_eodhd_key(Some("   ")),
        Err(spectra_core::Error::Invalid(_))
    ));
}

#[test]
fn the_settings_view_never_contains_the_key() {
    let (mut spectra, _) = world();
    spectra.set_eodhd_key(Some("user-key-123")).unwrap();
    let json = serde_json::to_string(&spectra.market_settings().unwrap()).unwrap();
    assert_eq!(json, r#"{"hasEodhdKey":true,"priceOrder":"eodhdFirst"}"#);
}
