-- The application's own key. It cannot change tables nor delete rooms.
DO $$
BEGIN
    IF NOT EXISTS (SELECT FROM pg_roles WHERE rolname = 'room_app') THEN
        CREATE ROLE room_app NOLOGIN;
    END IF;
END $$;
GRANT SELECT ON room TO room_app;
GRANT SELECT, INSERT, DELETE ON booking TO room_app;
GRANT SELECT, UPDATE (places_left) ON workshop TO room_app;
GRANT SELECT, INSERT, UPDATE ON errand TO room_app;
