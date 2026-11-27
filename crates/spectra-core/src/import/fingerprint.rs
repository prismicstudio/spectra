//! Fingerprints: the identity of a Raw Row that makes re-import idempotent.

use std::collections::HashMap;

use sha2::{Digest, Sha256};

use crate::adapter::ParsedRow;

/// Fingerprint of each row: a hash of the adapter id, the row's normalised
/// cells (canonical column order, trimmed) and its occurrence index among
/// identical rows earlier in the same file. Header language plays no part.
pub(super) fn fingerprints(adapter: &str, rows: &[ParsedRow]) -> Vec<String> {
    let mut seen: HashMap<Vec<&str>, usize> = HashMap::new();
    rows.iter()
        .map(|row| {
            let cells: Vec<&str> = row.cells.iter().map(|c| c.trim()).collect();
            let occurrence = seen.entry(cells.clone()).or_default();
            let mut hash = Sha256::new();
            hash.update(adapter.as_bytes());
            for cell in &cells {
                hash.update([0x1f]);
                hash.update(cell.as_bytes());
            }
            hash.update([0x1e]);
            hash.update(occurrence.to_string().as_bytes());
            *occurrence += 1;
            hex(&hash.finalize())
        })
        .collect()
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
