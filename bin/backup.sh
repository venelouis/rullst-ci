#!/usr/bin/env bash
# Makes a copy and proves that it comes back.
# Usage: bin/backup.sh FILE [DATABASE]
set -euo pipefail
cd "$(dirname "$0")/.."
file=${1:?"usage: backup.sh FILE [DATABASE]"} database=${2:-postgres}
count="SELECT (SELECT count(*) FROM room), (SELECT count(*) FROM booking), (SELECT count(*) FROM migration);"
db() { bash bin/db.sh psql --quiet --tuples-only --no-align --dbname="$1"; }

umask 077
bash bin/db.sh dump --dbname="$database" > "$file.new"
rehearsal=rehearsal_$$
echo "CREATE DATABASE $rehearsal;" | db postgres
trap 'echo "DROP DATABASE $rehearsal;" | db postgres' EXIT
db "$rehearsal" < "$file.new" > /dev/null
before=$(db "$database" <<< "$count") after=$(db "$rehearsal" <<< "$count")
if [[ $before != "$after" ]]; then
    echo "the copy does not match: $before and $after" >&2
    exit 1
fi
mv "$file.new" "$file"
echo "the copy came back: $after"
