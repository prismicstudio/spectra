-- The Broker an Account belongs to: the BrokerAdapter::id of its first
-- Import, e.g. 'degiro'. NULL until then; never changed after (ADR 0007).
ALTER TABLE accounts ADD COLUMN broker TEXT;
