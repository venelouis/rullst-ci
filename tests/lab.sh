#!/usr/bin/env bash
# The whole line on your own computer: no server, no container, no internet.
set -euo pipefail
cd "$(dirname "$0")/.."
lab=$(mktemp -d)
leave() {
    local pid
    for pid in "$lab"/*.pid; do [[ ! -f $pid ]] || kill "$(cat "$pid")" 2> /dev/null || true; done
    rm -r -- "${lab:?}"
}
trap leave EXIT
ok() { echo "ok  $1"; }
fail() { echo "NOT ok  $1" >&2; exit 1; }
# code EXPECTED "what it proves" COMMAND...
code() {
    local expected=$1 proof=$2 found=0; shift 2
    "$@" > "$lab/out" 2>&1 || found=$?
    [[ $found == "$expected" ]] || { cat "$lab/out" >&2; fail "$proof: ended with $found"; }
    ok "$proof"
}

# The recipes.
code 0 "our recipes are pinned and say what the robot may do" bash bin/recipes.sh .github/workflows
mkdir "$lab/recipes"
printf 'permissions:\n  contents: read\n      - uses: actions/checkout@v7\n' > "$lab/recipes/a.yml"
code 1 "a name that can move is refused" bash bin/recipes.sh "$lab/recipes"
printf 'jobs:\n      - uses: ./local\n' > "$lab/recipes/a.yml"
code 1 "a recipe without permissions is refused" bash bin/recipes.sh "$lab/recipes"
printf 'permissions: {}\n      - uses: ./local\n' > "$lab/recipes/a.yml"
code 0 "a local piece needs no fingerprint" bash bin/recipes.sh "$lab/recipes"

# Two releases of the real application, and a third that never opens.
for release in one two; do
    RELEASE=$release cargo build --quiet --locked --target-dir "$lab/target"
    cp "$lab/target/debug/release-line" "$lab/$release"
done
one=sha256:$(printf '1%.0s' {1..64}) two=sha256:$(printf '2%.0s' {1..64}) three=sha256:$(printf '3%.0s' {1..64})
ln -s one "$lab/$one"
ln -s two "$lab/$two"
printf '#!/bin/sh\nexit 1\n' > "$lab/$three"
chmod +x "$lab/$three"

# Stands for Podman: stops the old process and starts the chosen one.
cat > "$lab/start" <<START
#!/usr/bin/env bash
if [[ -f $lab/\$1.pid ]]; then
    kill "\$(cat "$lab/\$1.pid")" 2> /dev/null || true
    while kill -0 "\$(cat "$lab/\$1.pid")" 2> /dev/null; do sleep 0.05; done
fi
ADDRESS=127.0.0.1:\$2 "$lab/\$3" > /dev/null 2>&1 &
echo \$! > "$lab/\$1.pid"
START
chmod +x "$lab/start"
read -r STAGING_PORT PRODUCTION_PORT < <(python3 -c '
import socket
doors = [socket.socket() for _ in range(2)]
for door in doors: door.bind(("127.0.0.1", 0))
print(*(door.getsockname()[1] for door in doors))')
export STAGING_PORT PRODUCTION_PORT STATE=$lab/state START=$lab/start
live() { curl -fsS "http://127.0.0.1:$PRODUCTION_PORT/release"; }

code 2 "a tag is not a fingerprint" bash bin/promote.sh v1 staging
code 3 "nothing reaches production without a rehearsal" bash bin/promote.sh "$one" production
code 0 "the first image goes to staging" bash bin/promote.sh "$one" staging
code 0 "and then to production" bash bin/promote.sh "$one" production
[[ $(live) == one ]] || fail "release one is live"
code 0 "the second image is rehearsed" bash bin/promote.sh "$two" staging
[[ $(live) == one ]] || fail "rehearsing does not touch production"
code 0 "the same bytes go to production" bash bin/promote.sh "$two" production
[[ $(live) == two ]] || fail "release two is live"
code 1 "a broken image does not pass the rehearsal" bash bin/promote.sh "$three" staging
code 3 "so it cannot reach production" bash bin/promote.sh "$three" production
# Even if someone cheats in the rehearsal, production goes back by itself.
echo "$three" > "$STATE/staging"
code 1 "production refuses what is not well" bash bin/promote.sh "$three" production
[[ $(live) == two && $(cat "$STATE/production") == "$two" ]] || fail "release two is back"
ok "release two is back"
echo "The line works."
