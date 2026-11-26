//! Ordered fallback over providers of one kind. Any error falls through to
//! the next provider; an authentication failure also disables that provider
//! until the app restarts (the facade lives for one session).

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use super::ProviderError;

pub(crate) struct Slot<T: ?Sized> {
    pub provider: Arc<T>,
    pub source: &'static str,
    disabled: AtomicBool,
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
        self.slots.push(Slot {
            provider,
            source,
            disabled: AtomicBool::new(false),
        });
    }

    pub fn is_empty(&self) -> bool {
        self.slots.is_empty()
    }

    /// Providers still enabled this session, in order.
    pub fn enabled(&self) -> impl Iterator<Item = &Slot<T>> {
        self.slots
            .iter()
            .filter(|s| !s.disabled.load(Ordering::Relaxed))
    }

    /// Sources disabled this session after an authentication failure.
    pub fn disabled(&self) -> impl Iterator<Item = &'static str> + '_ {
        self.slots
            .iter()
            .filter(|s| s.disabled.load(Ordering::Relaxed))
            .map(|s| s.source)
    }

    /// Asks each enabled provider in turn until one answers. On failure,
    /// returns every provider's error.
    pub fn first<R>(
        &self,
        mut ask: impl FnMut(&T) -> Result<R, ProviderError>,
    ) -> Result<(R, &'static str), Vec<(&'static str, ProviderError)>> {
        let mut errors = Vec::new();
        for slot in self.enabled() {
            match ask(&slot.provider) {
                Ok(answer) => return Ok((answer, slot.source)),
                Err(error) => {
                    slot.note(&error);
                    errors.push((slot.source, error));
                }
            }
        }
        Err(errors)
    }
}

impl<T: ?Sized> Slot<T> {
    /// Records a provider error: an auth failure disables the provider.
    pub fn note(&self, error: &ProviderError) {
        if *error == ProviderError::Auth {
            log::warn!(
                "{}: authentication failed; disabled for this session",
                self.source
            );
            self.disabled.store(true, Ordering::Relaxed);
        }
    }
}
