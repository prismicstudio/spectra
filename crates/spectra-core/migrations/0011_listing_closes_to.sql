-- The latest day a successful fetch asked a Listing's closes up to, capped
-- at the day before the fetch (a day's close may not be published yet on
-- that day): its stored closes are complete up to then, even where the
-- provider has no close on that day (a weekend or holiday). A closed
-- Holding whose close date it reaches is not fetched again. NULL for
-- Listings fetched before this column existed; their latest stored close
-- stands in.
ALTER TABLE listings ADD COLUMN closes_to TEXT;
