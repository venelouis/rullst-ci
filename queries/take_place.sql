-- Reading and changing in a single step: nobody gets in between.
UPDATE workshop SET places_left = places_left - 1
WHERE id = :'workshop' AND places_left > 0
RETURNING places_left;
