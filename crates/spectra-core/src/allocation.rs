//! Allocation: how the market value of the Portfolio (or one Account), in
//! the Base Currency, splits over one dimension — Holding, currency, asset
//! type, domicile or sector tag.
//!
//! Holdings are valued like the Holdings list (latest close × latest
//! reference rate). A Holding without a price or a rate is not counted as
//! zero: it is listed in [`Allocation::unvalued`] instead.

use std::collections::BTreeMap;

use rusqlite::OptionalExtension;
use rust_decimal::RoundingStrategy;
use serde::{Deserialize, Serialize};

use crate::market::AssetType;
use crate::{
    AccountId, Currency, Decimal, Holding, HoldingQuery, InstrumentRef, Money, Result, Spectra,
};

/// What an [`Allocation`] splits the market value by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AllocationDimension {
    /// One slice per Holding.
    Holding,
    /// The currency the Holding is priced in.
    Currency,
    /// Stock, ETF, fund, bond or other, as the Listing resolver reported it.
    AssetType,
    /// Country of the ISIN prefix: where the Instrument is domiciled, not
    /// where its business is.
    Domicile,
    /// The user's sector tag; untagged Instruments share one bucket.
    Sector,
}

/// Input of [`Spectra::allocation`].
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AllocationQuery {
    /// One Account, or `None` for the Portfolio.
    #[serde(default)]
    pub account: Option<AccountId>,
    pub dimension: AllocationDimension,
}

/// One slice of an [`Allocation`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AllocationSlice {
    /// What the slice groups on: the ISIN, currency code, asset type
    /// (`AssetType::as_str`), ISO country code or sector tag. `None` for the
    /// bucket of Holdings without one (untagged, or no asset type known).
    pub key: Option<String>,
    /// Display text.
    pub label: String,
    /// Market value in the Base Currency (cents).
    pub value: Money,
    /// Share of the total, in percent (2 decimals).
    #[serde(with = "rust_decimal::serde::str")]
    pub percent: Decimal,
}

/// View model of the allocation of one dimension.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Allocation {
    pub dimension: AllocationDimension,
    pub base_currency: Currency,
    /// Market value of the valued Holdings; `None` when none is valued.
    pub total: Option<Money>,
    /// Largest first.
    pub slices: Vec<AllocationSlice>,
    /// Open Holdings left out for want of a price or a reference rate.
    pub unvalued: Vec<InstrumentRef>,
}

impl Spectra {
    /// The market value split by `query.dimension`.
    pub fn allocation(&self, query: &AllocationQuery) -> Result<Allocation> {
        let base_currency = self.base_currency()?;
        let holdings = self.list_holdings(&HoldingQuery {
            account: query.account,
            include_closed: false,
        })?;
        let mut unvalued = Vec::new();
        // key -> (label, value)
        let mut groups: BTreeMap<Option<String>, (String, Decimal)> = BTreeMap::new();
        for holding in holdings {
            let value = holding
                .valuation
                .as_ref()
                .and_then(|v| v.base.as_ref())
                .map(|b| b.market_value)
                .filter(|m| m.currency == base_currency);
            let Some(value) = value else {
                unvalued.push(holding.instrument);
                continue;
            };
            let (key, label) = self.group_of(query.dimension, &holding)?;
            groups.entry(key).or_insert((label, Decimal::ZERO)).1 += value.amount;
        }

        let total: Decimal = groups.values().map(|(_, v)| v).sum();
        let mut slices: Vec<AllocationSlice> = groups
            .into_iter()
            .map(|(key, (label, value))| AllocationSlice {
                key,
                label,
                value: Money::new(round(value), base_currency),
                percent: if total.is_zero() {
                    Decimal::ZERO
                } else {
                    round(value / total * Decimal::ONE_HUNDRED)
                },
            })
            .collect();
        slices.sort_by(|a, b| {
            b.value
                .amount
                .cmp(&a.value.amount)
                .then_with(|| a.label.to_lowercase().cmp(&b.label.to_lowercase()))
        });
        Ok(Allocation {
            dimension: query.dimension,
            base_currency,
            total: (!slices.is_empty()).then(|| Money::new(round(total), base_currency)),
            slices,
            unvalued,
        })
    }

    /// The slice a Holding belongs to: (key, label).
    fn group_of(
        &self,
        dimension: AllocationDimension,
        holding: &Holding,
    ) -> Result<(Option<String>, String)> {
        Ok(match dimension {
            AllocationDimension::Holding => (
                Some(holding.instrument.isin.clone()),
                holding.instrument.name.clone(),
            ),
            AllocationDimension::Currency => {
                let currency = holding
                    .valuation
                    .as_ref()
                    .map(|v| v.market_value.currency.to_string())
                    .unwrap_or_default();
                (Some(currency.clone()), currency)
            }
            AllocationDimension::AssetType => match self.asset_type(&holding.instrument.isin)? {
                Some(asset_type) => (
                    Some(asset_type.as_str().to_owned()),
                    label(asset_type).into(),
                ),
                None => (None, "Unknown".into()),
            },
            AllocationDimension::Domicile => {
                let country: String = holding.instrument.isin.chars().take(2).collect();
                (Some(country.clone()), country)
            }
            AllocationDimension::Sector => {
                let isins: Vec<&str> = std::iter::once(holding.instrument.isin.as_str())
                    .chain(holding.previous_isins.iter().map(String::as_str))
                    .collect();
                match self.sector_of(&isins)? {
                    Some(sector) => (Some(sector.clone()), sector),
                    None => (None, "Untagged".into()),
                }
            }
        })
    }

    /// The asset type the Listing resolver reported; `None` while unresolved.
    fn asset_type(&self, isin: &str) -> Result<Option<AssetType>> {
        let asset_type: Option<Option<String>> = self
            .conn
            .prepare_cached("SELECT asset_type FROM instruments WHERE isin = ?1")?
            .query_row([isin], |r| r.get(0))
            .optional()?;
        Ok(asset_type.flatten().map(|s| AssetType::parse(&s)))
    }
}

fn label(asset_type: AssetType) -> &'static str {
    match asset_type {
        AssetType::Stock => "Stock",
        AssetType::Etf => "ETF",
        AssetType::Fund => "Fund",
        AssetType::Bond => "Bond",
        AssetType::Other => "Other",
    }
}

fn round(amount: Decimal) -> Decimal {
    amount
        .round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero)
        .normalize()
}
