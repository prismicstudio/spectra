//! The cost method: the single place that decides how acquisitions and
//! disposals move a Holding's cost. MVP is Average Cost only; FIFO would add
//! a [`CostMethod`] variant (and lots to [`Held`]) here.

use crate::Decimal;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum CostMethod {
    #[default]
    AverageCost,
}

/// A quantity held and its total cost, in one currency.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Held {
    pub quantity: Decimal,
    pub cost: Decimal,
}

impl Held {
    pub fn average_cost(&self) -> Decimal {
        if self.quantity.is_zero() {
            Decimal::ZERO
        } else {
            self.cost / self.quantity
        }
    }
}

/// Something that changes what is held.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Change {
    /// A Buy: `quantity` units for `cost` (fees included).
    Acquire { quantity: Decimal, cost: Decimal },
    /// A Sell: `quantity` units for `proceeds` (net of fees).
    Dispose {
        quantity: Decimal,
        proceeds: Decimal,
    },
    /// A Corporate Action: the Holding now counts `quantity` units, at
    /// unchanged total cost.
    Requantify { quantity: Decimal },
}

/// Applies `change` to `held`; returns the Realized P/L it produces.
pub(crate) fn book(method: CostMethod, held: &mut Held, change: Change) -> Decimal {
    match (method, change) {
        (CostMethod::AverageCost, Change::Acquire { quantity, cost }) => {
            held.quantity += quantity;
            held.cost += cost;
            Decimal::ZERO
        }
        (CostMethod::AverageCost, Change::Dispose { quantity, proceeds }) => {
            let units = held.quantity.max(Decimal::ZERO);
            let released = if quantity >= units {
                held.cost
            } else {
                held.cost * quantity / units
            };
            held.quantity -= quantity;
            held.cost -= released;
            if held.quantity <= Decimal::ZERO {
                held.cost = Decimal::ZERO;
            }
            proceeds - released
        }
        (CostMethod::AverageCost, Change::Requantify { quantity }) => {
            held.quantity = quantity;
            Decimal::ZERO
        }
    }
}
