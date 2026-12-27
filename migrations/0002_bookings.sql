CREATE EXTENSION IF NOT EXISTS btree_gist;
CREATE TABLE booking (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    request uuid NOT NULL UNIQUE, -- chosen by whoever asks
    room_id bigint NOT NULL REFERENCES room (id),
    who text NOT NULL CHECK (char_length(who) BETWEEN 1 AND 60),
    during tstzrange NOT NULL CHECK (lower(during) IS NOT NULL AND upper(during) IS NOT NULL),
    -- The same room at times that overlap: the database itself refuses.
    CONSTRAINT one_at_a_time EXCLUDE USING gist (room_id WITH =, during WITH &&)
);
