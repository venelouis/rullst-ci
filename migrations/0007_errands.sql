CREATE TABLE errand (
    id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
    what text NOT NULL,
    state text NOT NULL DEFAULT 'waiting' CHECK (state IN ('waiting', 'working', 'done')),
    taken_at timestamptz
);
-- Only the waiting ones matter to the queue, so only they enter the index.
CREATE INDEX errand_waiting ON errand (id) WHERE state = 'waiting';
