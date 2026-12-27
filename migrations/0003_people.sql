-- Give up quickly instead of holding everyone behind this change.
SET LOCAL lock_timeout = '2s';
ALTER TABLE booking ADD COLUMN people integer;
-- NOT VALID: new rows obey at once. The old ones are checked later.
ALTER TABLE booking ADD CONSTRAINT people_known
    CHECK (people IS NOT NULL AND people BETWEEN 1 AND 500) NOT VALID;
