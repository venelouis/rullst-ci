CREATE TABLE room (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    name text NOT NULL UNIQUE CHECK (char_length(name) BETWEEN 1 AND 60),
    seats integer NOT NULL CHECK (seats BETWEEN 1 AND 500),
    created_at timestamptz NOT NULL DEFAULT now()
);
INSERT INTO room (name, seats) VALUES ('Blue', 30), ('Green', 12);
