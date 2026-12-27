UPDATE errand SET state = 'working', taken_at = now()
WHERE id = (
    SELECT id FROM errand WHERE state = 'waiting'
    ORDER BY id
    -- Someone is holding the first one? Take the next instead of waiting.
    FOR UPDATE SKIP LOCKED LIMIT 1
)
RETURNING id, what;
