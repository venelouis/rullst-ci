#!/usr/bin/env bash
# Everything the lessons promise, on a new database that vanishes at the end.
set -euo pipefail
cd "$(dirname "$0")/.."
lab=$(mktemp -d)
export DB_HOME=$lab/db
leave() { bash bin/db.sh stop > /dev/null || true; rm -r -- "${lab:?}"; }
trap leave EXIT
ok() { echo "ok  $1"; }
fail() { echo "NOT ok  $1" >&2; exit 1; }
# same FOUND EXPECTED "what it proves"
same() { if [[ $1 == "$2" ]]; then ok "$3"; else fail "$3: found '$1'"; fi; }
sql() { bash bin/db.sh psql --quiet --tuples-only --no-align "$@"; }
# The code of the error, or "none".
code() { { sql --set=VERBOSITY=sqlstate "$@" 2>&1 > /dev/null || true; } | sed -nE 's/.*ERROR: +([0-9A-Z]{5}).*/\1/p' | grep . || echo none; }

bash bin/db.sh start > /dev/null
same "$(bash bin/migrate.sh | wc -l | tr -d ' ')" 8 "a new database receives every change"
same "$(bash bin/migrate.sh)" "" "running again changes nothing"
sql <<< "UPDATE migration SET content = 'edited' WHERE name = '0001_rooms';"
if bash bin/migrate.sh 2> "$lab/err"; then fail "an edited change is refused"; else ok "an edited change is refused"; fi
sql --set=content="$(cat migrations/0001_rooms.sql)" <<< "UPDATE migration SET content = :'content' WHERE name = '0001_rooms';"

# book REQUEST ROOM WHO START FINISH
book() {
    "${call:-sql}" --set=request="00000000-0000-4000-8000-00000000000$1" --set=room="$2" --set=who="$3" --set=people=5 \
        --set=start="2030-05-06 $4+00" --set=finish="2030-05-06 $5+00" < queries/book.sql
}
same "$(book 1 1 ana 09:00 10:00)" "1|created" "a booking"
same "$(book 1 1 ana 09:00 10:00)" "1|already there" "the same request does not book twice"
same "$(book 1 1 leo 09:00 10:00)" "1|different request" "the same key with other words is noticed"
same "$(call=code book 2 1 leo 09:30 10:30)" 23P01 "times that overlap are refused"
same "$(book 3 1 leo 10:00 11:00 | cut -d'|' -f2)" created "one ends when the other begins"
same "$(book 4 2 leo 09:30 10:30 | cut -d'|' -f2)" created "another room is free"
same "$(call=code book 5 99 leo 09:00 10:00)" 23503 "a room that does not exist"
same "$(call=code book 6 2 '' 12:00 13:00)" 23514 "a booking without a name"

# Two people at the same moment.
for request in 7 8; do call=code book $request 1 rui 15:00 16:00 > "$lab/$request" & done
wait
# The other hears "taken" (23P01), or 40P01 when each was waiting for the other: then it asks again.
same "$(sort "$lab/7" "$lab/8" | sed 's/40P01/23P01/' | tr '\n' ' ')" "23P01 none " "at the same moment, only one gets the room"
same "$(sql <<< "SELECT count(*) FROM booking WHERE who = 'rui';")" 1 "and there is a single booking"
for person in {1..8}; do sql --set=workshop=1 < queries/take_place.sql > "$lab/place$person" & done
wait
same "$(cat "$lab"/place* | sort | tr '\n' ' ')" "0 1 2 " "eight people, three places: three get in"

# The queue: one worker holds the first errand while the other asks.
sql <<< "INSERT INTO errand (what) VALUES ('water the plants'), ('close the windows');"
{ echo "BEGIN;"; cat queries/next_errand.sql; echo "SELECT pg_sleep(1.5); COMMIT;"; } | sql > "$lab/slow" &
for _ in {1..50}; do
    [[ $(sql <<< "SELECT count(*) FROM pg_stat_activity WHERE wait_event = 'PgSleep';") == 1 ]] && break
    sleep 0.1
done
same "$(sql < queries/next_errand.sql)" "2|close the windows" "the second worker takes the next one"
wait
same "$(head -1 "$lab/slow")" "1|water the plants" "and the first keeps its own"
same "$(sql < queries/next_errand.sql)" "" "an empty queue answers nothing"

# The index is used once there is enough to look for.
sql <<'SQL'
INSERT INTO booking (request, room_id, who, people, during)
SELECT gen_random_uuid(), 2, 'person ' || n % 500, 2, tstzrange(start, start + interval '1 hour')
FROM (SELECT n, timestamptz '2031-01-01 00:00+00' + n * interval '1 hour' AS start FROM generate_series(1, 20000) AS n) AS many;
ANALYZE booking;
SQL
sql --set=who='person 7' --set=after=2031-01-01 < queries/my_bookings.sql > "$lab/plan"
if grep -q booking_by_person "$lab/plan"; then ok "the search uses the index"; else cat "$lab/plan"; fail "the search uses the index"; fi

same "$(code --dbname=postgres <<< "SET ROLE room_app; DROP TABLE booking;")" 42501 "the application cannot drop a table"
same "$(code --dbname=postgres <<< "SET ROLE room_app; UPDATE room SET seats = 1;")" 42501 "nor change a room"
same "$(sql <<< "SET ROLE room_app; SELECT count(*) FROM room;")" 2 "but it can read the rooms"

same "$(bash bin/backup.sh "$lab/copy.sql")" "the copy came back: 2|20004|8" "the copy was made and restored"
same "$(sql <<< "SELECT count(*) FROM pg_database WHERE datname LIKE 'rehearsal%';")" 0 "the rehearsal database is gone"
bash bin/db.sh stop > /dev/null
if [[ $(cat "$DB_HOME/kind" 2> /dev/null) == "" ]]; then ok "and the database is closed"; fi
echo "The database keeps its promises."
