set -e
export CARGO_PROFILE_DEV_DEBUG=0
git worktree add -q --detach /tmp/cand ac882187a; mkdir -p /tmp/cand/rullst-capital/examples; cp rullst-capital/examples/zz_cancel.rs /tmp/cand/rullst-capital/examples/
cd /tmp/cand; git log --oneline -1; git status --short
cargo build -q --locked -p rullst-capital --features quota-sql,webhook-sql,axum --example zz_cancel 2>&1 | tail -30
set +e
sudo sysctl -w net.ipv4.ip_local_port_range="10000 65000" net.ipv4.tcp_tw_reuse=1 net.ipv4.tcp_max_tw_buckets=20000 >/dev/null
X=; case $1 in mysql*) X=--mysqlx=0;; esac
docker run -q -d --network host --name db -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=1 -e MARIADB_DATABASE=load -e MYSQL_ALLOW_EMPTY_PASSWORD=1 -e MYSQL_DATABASE=load $1 --port=3301 --max-connections=2000 --max-connect-errors=100000000 $X >/dev/null
sleep 45; docker exec db sh -c 'mariadb --version || mysqld --version' 2>/dev/null
export URL=mysql://root@127.0.0.1:3301/load; E=target/debug/examples/zz_cancel
for us in 12000 3000; do for r in 1 2 3; do for w in any-select any-tx begin store; do echo "## 0 to $us us"; ORM=1 MAX_US=$us WAYS=$w timeout -k 5 240 $E 2>&1 | cut -c1-260 || echo "exit $?"; done; done; done
echo "## CONTROL: nobody stops waiting"; for w in any-tx store; do ORM=1 MAX_US=600000000 WAYS=$w timeout -k 5 240 $E 2>&1 | cut -c1-260; done
echo "## CONTROL: plain pool without the hook"; for w in any-tx store; do MAX_US=12000 WAYS=$w timeout -k 5 300 $E 2>&1 | cut -c1-260; done; exit 0
