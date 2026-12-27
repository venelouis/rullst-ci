-- Needs: request, room, who, people, start, finish.
WITH made AS (
    INSERT INTO booking (request, room_id, who, people, during)
    VALUES (:'request', :'room', :'who', :'people', tstzrange(:'start', :'finish'))
    ON CONFLICT (request) DO NOTHING
    RETURNING id
)
SELECT id, 'created' AS answer FROM made
UNION ALL
SELECT id, CASE
    WHEN (room_id, who, people, during)
        = (:'room', :'who', :'people', tstzrange(:'start', :'finish')) THEN 'already there'
    ELSE 'different request' END
FROM booking WHERE request = :'request';
