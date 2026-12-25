export CARGO_PROFILE_DEV_DEBUG=0; git fetch -q https://github.com/Rullst/Rullst.git tag v13.0.0
for v in v13.0.0 ac882187a; do git worktree add -q --detach /tmp/$v $v; mkdir -p /tmp/$v/rullst-auth/examples; cp rullst-auth/examples/zz_double.rs /tmp/$v/rullst-auth/examples/; (cd /tmp/$v; CARGO_TARGET_DIR=/tmp/t-$v cargo build -q --locked -p rullst-auth --features session-registry-mysql --example zz_double 2>&1 | grep -E "^error" -A9); done
docker run -q -d --network host --name db -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=1 -e MARIADB_DATABASE=load mariadb:11.8 --port=3301 >/dev/null; sleep 30
for i in 1 2 3; do for v in ac882187a v13.0.0; do echo "## $v round $i"; URL=mysql://root@127.0.0.1:3301/load /tmp/t-$v/debug/examples/zz_double 2>/dev/null | cut -c1-260; done; done; exit 0
