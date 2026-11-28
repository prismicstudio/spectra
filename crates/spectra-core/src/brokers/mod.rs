//! Broker Adapters shipped with Spectra.

pub mod degiro;
#[cfg(feature = "test-broker")]
pub mod test_broker;
