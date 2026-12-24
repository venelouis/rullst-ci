set -e
docker run -q -d --name pg -e POSTGRES_HOST_AUTH_METHOD=trust -e POSTGRES_DB=load -p 15432:5432 postgres:17 >/dev/null
docker run -q -d --name db1 -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=1 -e MARIADB_DATABASE=load -p 13301:3306 mariadb:11.8 >/dev/null
for w in cand:ac882187 first:3ac7363f6; do git worktree add -q --detach /tmp/${w%%:*} ${w##*:}; cp rullst-capital/examples/zz_pgclaim.rs /tmp/${w%%:*}/rullst-capital/examples/; done
F="-q -p rullst-capital --features quota-sql --example zz_pgclaim"
CARGO_TARGET_DIR=/tmp/t1 cargo build $F; (cd /tmp/cand; CARGO_TARGET_DIR=/tmp/t2 cargo build $F); (cd /tmp/first; CARGO_TARGET_DIR=/tmp/t3 cargo build $F)
sleep 20; set +e
for u in postgres://postgres@127.0.0.1:15432/load mysql://root@127.0.0.1:13301/load sqlite:/tmp/q.db?mode=rwc; do for v in 2 3 1; do echo "#### ${u%%:*} $(echo 34ca401c1 ac882187 3ac7363f6 | cut -d' ' -f$v)"; URL=$u /tmp/t$v/debug/examples/zz_pgclaim 2>&1; done; done
