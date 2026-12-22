set +e
F="-p rullst-orm --features drivers-all"
bin() { ls -t $1/debug/build/rullst-orm/*/out/zz_rv-* $1/debug/deps/zz_rv-* 2>/dev/null | grep -v '\.d$' | head -1; }
git fetch -q --depth 1 https://github.com/Rullst/Rullst 0b626f448a00de7ee2639226c51a9b329ee0cf27 && git worktree add -q /tmp/wmain FETCH_HEAD
cp rullst-orm/tests/zz_rv.rs /tmp/wmain/rullst-orm/tests/
CARGO_TARGET_DIR=/tmp/t-new cargo test $F --test zz_rv --no-run 2>&1 | tail -4; cp $(bin /tmp/t-new) /tmp/new || exit 1
sed -i 's/^const SWEEP: usize = 64;/const SWEEP: usize = 480;/' rullst-orm/src/outbox/claim_mysql.rs; grep -n '^const SWEEP' rullst-orm/src/outbox/claim_mysql.rs
CARGO_TARGET_DIR=/tmp/t-new cargo test $F --test zz_rv --no-run 2>&1 | tail -1; cp $(bin /tmp/t-new) /tmp/new480
(cd /tmp/wmain; CARGO_TARGET_DIR=/tmp/t-main cargo test $F --test zz_rv --no-run 2>&1 | tail -1); cp $(bin /tmp/t-main) /tmp/main
p() { b=$1; shift; env "$@" /tmp/$b --nocapture 2>&1 | grep -v '^running\|^$\|^test ' ; }
start() { docker rm -fv rvod-x >/dev/null 2>&1; case $1 in mysql*) unset MARIA; docker run -d --name rvod-x -e MYSQL_ROOT_PASSWORD=root -e MYSQL_DATABASE=t -p 33073:3306 $1 >/dev/null 2>&1; C=mysql;; *) export MARIA=1; docker run -d --name rvod-x -e MARIADB_ROOT_PASSWORD=root -e MARIADB_DATABASE=t -p 33073:3306 $1 >/dev/null 2>&1; C=mariadb;; esac
  export URL=mysql://root:root@127.0.0.1:33073/t; for i in $(seq 60); do sleep 2; docker exec rvod-x $C -h127.0.0.1 -uroot -proot -e 'select 1' t >/dev/null 2>&1 && break; done; sleep 3; }
for img in mysql:8.0 mysql:9.5 mariadb:11.8 mariadb:10.6; do start $img; echo "#### $img"
  p new MODE=install LABEL=$img
  p new MODE=locks LABEL=$img STREAM=lk
  for b in new main new480; do p $b MODE=short LABEL=$b STREAM=sh$b N=50000; docker exec rvod-x $C -uroot -proot t -e 'TRUNCATE rullst_outbox' 2>/dev/null; done
done
docker rm -fv rvod-x >/dev/null
