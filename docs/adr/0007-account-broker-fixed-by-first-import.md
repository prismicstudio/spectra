# An Account's Broker is stored, fixed by its first Import

An Account belongs to exactly one Broker, so Spectra stores the Broker on the Account and rejects Imports of another Broker's exports into it. The Broker is not asked for when the Account is created: the Broker Adapter detects it from the file, and the first Import sets it. After that it never changes, not even when every Import is deleted, so the Account stays explicitly tied to one real broker account.

## Considered Options

- **Derive the Broker from the Account's current Imports**: no stored value, but the Account silently forgets its Broker once emptied and could then take another Broker's exports.
- **Ask for the Broker when creating the Account**: explicit from the start, but an extra choice for the user while only the file can say for sure which Broker it came from.
