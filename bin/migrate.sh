#!/usr/bin/env bash
# Applies, in order, the changes this database has not received yet.
# Usage: bin/migrate.sh [DATABASE]
set -euo pipefail
cd "$(dirname "$0")/.."
database=${1:-postgres}
db() { bash bin/db.sh psql --quiet --tuples-only --no-align --dbname="$database" "$@"; }

db <<'SQL'
SET client_min_messages = warning;
CREATE TABLE IF NOT EXISTS migration (
    name text PRIMARY KEY,
    content text NOT NULL,
    applied_at timestamptz NOT NULL DEFAULT now()
);
SQL
for file in migrations/*.sql; do
    name=$(basename "$file" .sql)
    known=$(db --set=name="$name" --set=content="$(cat "$file")" <<< "SELECT content = :'content' FROM migration WHERE name = :'name';")
    case $known in
        t) continue ;;
        f) echo "$name was changed after being applied: write a new one" >&2; exit 1 ;;
    esac
    # The change and its record go in together, or neither does.
    db --single-transaction --set=name="$name" --set=content="$(cat "$file")" < <(
        cat "$file"
        echo "INSERT INTO migration (name, content) VALUES (:'name', :'content');"
    )
    echo "applied $name"
done
