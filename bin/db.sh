#!/usr/bin/env bash
# A PostgreSQL only for this lab. It opens no network port.
# Usage: bin/db.sh start | stop | psql [arguments] | dump [arguments]
set -euo pipefail
cd "$(dirname "$0")/.."
home=${DB_HOME:-$PWD/.database}
image=docker.io/library/postgres:17-alpine

# The programs installed on this computer, or else a container.
for folder in "$(dirname "$(command -v initdb || echo /none/initdb)")" /usr/lib/postgresql/*/bin /opt/homebrew/opt/postgresql@*/bin; do
    if [[ -x $folder/initdb && -x $folder/pg_ctl ]]; then local=$folder; fi
done
engine=$(command -v podman || command -v docker || true)

inside() {
    local tool=$1; shift
    [[ -f $home/kind ]] || { echo "start it first: bash bin/db.sh start" >&2; exit 2; }
    if [[ $(cat "$home/kind") == local ]]; then
        "$local/$tool" --host="$(cat "$home/socket")" --username=postgres "$@"
    else
        "$engine" exec -i "$(cat "$home/name")" "$tool" --username=postgres "$@"
    fi
}

case ${1:-} in
    start)
        [[ ! -f $home/kind ]] || { echo "it is already open"; exit 0; }
        if [[ -n ${local:-} ]]; then
            mkdir -p "$home"
            # A socket's address must be short, wherever this folder is.
            socket=$(mktemp -d /tmp/room.XXXXXX)
            echo "$socket" > "$home/socket"
            [[ -d $home/data ]] || "$local/initdb" --pgdata="$home/data" --username=postgres --auth=trust --encoding=UTF8 --locale=C > "$home/log"
            "$local/pg_ctl" --pgdata="$home/data" --log="$home/log" --wait --silent \
                --options="-c listen_addresses='' -c unix_socket_directories='$socket' -c timezone=UTC" start
            echo local > "$home/kind"
        elif [[ -n $engine ]]; then
            mkdir -p "$home"
            name=room-booking-$(printf '%s' "$home" | cksum | cut -d' ' -f1)
            "$engine" run --detach --rm --name "$name" --network=none --env POSTGRES_HOST_AUTH_METHOD=trust "$image" > "$home/log"
            echo "$name" > "$home/name"
            echo container > "$home/kind"
            # The image starts twice: the last time, process 1 is the database.
            for _ in {1..60}; do
                if [[ $("$engine" exec "$name" cat /proc/1/comm) == postgres ]] && inside pg_isready --quiet; then break; fi
                sleep 0.5
            done
            inside pg_isready
        else
            echo "install PostgreSQL, Podman or Docker first" >&2
            exit 2
        fi
        echo "open" ;;
    stop)
        [[ -f $home/kind ]] || { echo "it is already closed"; exit 0; }
        if [[ $(cat "$home/kind") == local ]]; then
            "$local/pg_ctl" --pgdata="$home/data" --mode=fast --silent stop
            rmdir "$(cat "$home/socket")"
        else
            "$engine" stop "$(cat "$home/name")" > /dev/null
        fi
        rm "$home/kind"
        echo "closed" ;;
    psql) shift; inside psql --no-psqlrc --set=ON_ERROR_STOP=1 "$@" ;;
    dump) shift; inside pg_dump "$@" ;;
    *) echo "usage: db.sh start | stop | psql | dump" >&2; exit 2 ;;
esac
