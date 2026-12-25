export CARGO_PROFILE_DEV_DEBUG=0
git worktree add -q --detach /tmp/old ac882187a; mkdir -p /tmp/old/rullst-auth/examples; cp rullst-auth/examples/zz_double.rs /tmp/old/rullst-auth/examples/
B="cargo build -q --locked -p rullst-auth --features session-registry-mysql --example zz_double"
$B 2>&1 | grep -E "^error" -A9; (cd /tmp/old; CARGO_TARGET_DIR=/tmp/t-old $B 2>&1 | grep -E "^error" -A9)
docker run -q -d --network host --name db -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=1 -e MARIADB_DATABASE=load mariadb:11.8 --port=3301 >/dev/null; sleep 30
for i in 1 2 3; do for v in target /tmp/t-old; do echo "## $v round $i"; URL=mysql://root@127.0.0.1:3301/load $v/debug/examples/zz_double 2>/dev/null | cut -c1-260; done; done; exit 0
