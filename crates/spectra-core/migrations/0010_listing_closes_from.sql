-- The earliest day a successful fetch asked a Listing's closes from: its
-- stored closes are complete from then on, even where the provider has no
-- close on that day (a weekend or holiday). NULL for Listings fetched before
-- this column existed; their earliest stored close stands in.
ALTER TABLE listings ADD COLUMN closes_from TEXT;
