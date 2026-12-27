UPDATE booking SET people = 1 WHERE people IS NULL;
ALTER TABLE booking VALIDATE CONSTRAINT people_known;
