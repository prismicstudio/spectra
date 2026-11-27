use spectra_core::{Currency, Decimal, Money};

#[test]
fn money_is_exact_and_reaches_the_frontend_as_a_decimal_string() {
    let price: Money = Money::new("0.1".parse().unwrap(), Currency::new("eur").unwrap());
    let total = Money::new(price.amount * Decimal::from(3), price.currency);

    assert_eq!(
        serde_json::to_value(total).unwrap(),
        serde_json::json!({ "amount": "0.3", "currency": "EUR" })
    );
}

#[test]
fn currencies_are_three_letter_codes() {
    assert!(Currency::new("EURO").is_err());
    assert!(Currency::new("E1R").is_err());
    assert_eq!(Currency::new("usd").unwrap().as_str(), "USD");
}
