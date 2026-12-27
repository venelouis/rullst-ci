#!/usr/bin/env bash
# Takes one image to one environment, and goes back by itself if it is not well.
# Usage: bin/promote.sh DIGEST staging|production
set -euo pipefail
cd "$(dirname "$0")/.."
usage="usage: promote.sh DIGEST staging|production"
digest=${1:?"$usage"} environment=${2:?"$usage"}
state=${STATE:-state} start=${START:-bin/start.sh}
stop() { echo "$1" >&2; exit "$2"; }

[[ $digest =~ ^sha256:[0-9a-f]{64}$ ]] || stop "use the fingerprint (sha256:...), not a name that can change" 2
case $environment in
    staging) port=${STAGING_PORT:-8081} ;;
    production) port=${PRODUCTION_PORT:-8080} ;;
    *) stop "$usage" 2 ;;
esac
mkdir -p "$state"
now() { if [[ -f $state/$1 ]]; then cat "$state/$1"; fi; }

# The stage only receives what was rehearsed, byte by byte.
if [[ $environment == production && $(now staging) != "$digest" ]]; then
    stop "this image is not the one in staging" 3
fi

well() {
    for _ in {1..10}; do
        [[ $(curl -fsS --max-time 1 "http://127.0.0.1:$port/health" 2> /dev/null) == ok ]] && return
        sleep 0.2
    done
    return 1
}

previous=$(now "$environment")
if bash "$start" "$environment" "$port" "$digest" && well; then
    # Written aside and renamed: nobody ever reads half a line.
    echo "$digest" > "$state/$environment.new"
    mv "$state/$environment.new" "$state/$environment"
    echo "$environment: $digest"
    exit
fi
echo "$environment: the new image is not well" >&2
[[ -n $previous ]] || stop "there is no previous image to go back to" 1
if ! { bash "$start" "$environment" "$port" "$previous" && well; }; then
    stop "the previous one is not well either: call someone" 4
fi
stop "back to $previous" 1
