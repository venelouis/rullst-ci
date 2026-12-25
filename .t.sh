export CARGO_PROFILE_DEV_DEBUG=0
cargo build -q --locked -p rullst-auth --features session-registry-mysql --example zz_double 2>&1 | grep -E "^error" -A9
docker run -q -d --network host --name db -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=1 -e MARIADB_DATABASE=load mariadb:11.8 --port=3301 >/dev/null; sleep 30
for i in 1 2; do echo "## new round $i"; URL=mysql://root@127.0.0.1:3301/load target/debug/examples/zz_double 2>/dev/null | cut -c1-260; done; exit 0
