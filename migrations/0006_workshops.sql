CREATE TABLE workshop (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    name text NOT NULL UNIQUE,
    places_left integer NOT NULL CHECK (places_left >= 0)
);
INSERT INTO workshop (name, places_left) VALUES ('Paper planes', 3);
