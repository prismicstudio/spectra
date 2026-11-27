//! Rows with an Override become a single-row Transaction of the user's type.

use super::Pool;

pub(super) fn group(pool: &mut Pool) {
    let overridden: Vec<_> = pool
        .open()
        .filter_map(|r| r.override_type.map(|t| (r.index, t)))
        .collect();
    for (index, transaction_type) in overridden {
        pool.group(transaction_type, &[index]);
    }
}
