//! The cost-basis method: the single place that decides how acquisitions and
//! disposals move a position's cost. MVP is Average Cost only; FIFO would add
//! a [`CostBasisMethod`] variant (and lots to [`Position`]) here.

use crate::Decimal;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) enum CostBasisMethod {
    #[default]
    AverageCost,
}

/// A quantity held and its total cost, in one currency.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Position {
    pub quantity: Decimal,
    pub cost: Decimal,
}

impl Position {
    pub fn average_cost(&self) -> Decimal {
        if self.quantity.is_zero() {
            Decimal::ZERO
        } else {
            self.cost / self.quantity
        }
    }
}

/// Something that changes a position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Movement {
    /// A Buy: `quantity` units for `cost` (fees included).
    Acquire { quantity: Decimal, cost: Decimal },
    /// A Sell: `quantity` units for `proceeds` (net of fees).
    Dispose {
        quantity: Decimal,
        proceeds: Decimal,
    },
    /// A Corporate Action: the position now counts `quantity` units, at
    /// unchanged total cost.
    Requantify { quantity: Decimal },
}

/// Applies `movement` to `position`; returns the Realized P/L it produces.
pub(crate) fn book(
    method: CostBasisMethod,
    position: &mut Position,
    movement: Movement,
) -> Decimal {
    match (method, movement) {
        (CostBasisMethod::AverageCost, Movement::Acquire { quantity, cost }) => {
            position.quantity += quantity;
            position.cost += cost;
            Decimal::ZERO
        }
        (CostBasisMethod::AverageCost, Movement::Dispose { quantity, proceeds }) => {
            let held = position.quantity.max(Decimal::ZERO);
            let released = if quantity >= held {
                position.cost
            } else {
                position.cost * quantity / held
            };
            position.quantity -= quantity;
            position.cost -= released;
            if position.quantity <= Decimal::ZERO {
                position.cost = Decimal::ZERO;
            }
            proceeds - released
        }
        (CostBasisMethod::AverageCost, Movement::Requantify { quantity }) => {
            position.quantity = quantity;
            Decimal::ZERO
        }
    }
}
