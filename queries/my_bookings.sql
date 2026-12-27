EXPLAIN (COSTS OFF)
SELECT room_id, during FROM booking
WHERE who = :'who' AND lower(during) >= :'after'
ORDER BY lower(during) LIMIT 20;
