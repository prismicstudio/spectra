//! Ordered fallback over providers of one kind: any error falls through to
//! the next provider.

use std::sync::Arc;

use super::ProviderError;

pub(crate) struct Slot<T: ?Sized> {
    pub provider: Arc<T>,
    pub source: &'static str,
}

pub(crate) struct Chain<T: ?Sized> {
    slots: Vec<Slot<T>>,
}

impl<T: ?Sized> Default for Chain<T> {
    fn default() -> Self {
        Self { slots: Vec::new() }
    }
}

impl<T: ?Sized> Chain<T> {
    pub fn push(&mut self, provider: Arc<T>, source: &'static str) {
        self.slots.push(Slot { provider, source });
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// The providers, in order.
    pub fn slots(&self) -> impl Iterator<Item = &Slot<T>> {
        self.slots.iter()
    }

    /// Asks each provider in turn until one answers. On failure, returns
    /// every provider's error.
    pub fn first<R>(
        &self,
        mut ask: impl FnMut(&T) -> Result<R, ProviderError>,
    ) -> Result<(R, &'static str), Vec<(&'static str, ProviderError)>> {
        let mut errors = Vec::new();
        for slot in &self.slots {
            match ask(&slot.provider) {
                Ok(answer) => return Ok((answer, slot.source)),
                Err(error) => errors.push((slot.source, error)),
            }
        }
        Err(errors)
    }
}
