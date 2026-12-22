set +e; r=0
F="-p rullst-orm --features drivers-all"
export RULLST_REQUIRE_TESTCONTAINERS=1
bin() { ls -t $1/debug/build/rullst-orm/*/out/zz_rv-* $1/debug/deps/zz_rv-* 2>/dev/null | grep -v '\.d$' | head -1; }
git fetch -q --depth 1 https://github.com/Rullst/Rullst refs/tags/v13.0.0:refs/tags/v13.0.0 && git worktree add -q /tmp/w13 v13.0.0
git fetch -q --depth 1 https://github.com/Rullst/Rullst 0b626f448a00de7ee2639226c51a9b329ee0cf27 && git worktree add -q /tmp/wmain FETCH_HEAD
git fetch -q --depth 1 https://github.com/Rullst/Rullst b46f29c752da7e274a1b98951655663442ec0005 && git worktree add -q /tmp/wold FETCH_HEAD
for d in "$PWD new" "/tmp/w13 v130" "/tmp/wmain main" "/tmp/wold old"; do set -- $d
  [ $1 = $PWD ] || cp rullst-orm/tests/zz_rv.rs $1/rullst-orm/tests/
  (cd $1 && CARGO_TARGET_DIR=/tmp/t-$2 cargo test $F --test zz_rv --no-run 2>&1 | grep -A12 "^error" ); cp $(bin /tmp/t-$2) /tmp/$2 || exit 1; done
p() { b=$1; shift; env "$@" timeout -k 5 200 /tmp/$b --nocapture 2>&1 | grep -E '^(INSTALL|WORK|CHECK|DEADLOCKS|EXPIRE|SWEEP|SHORT|PERF)|panicked|rror' ; }
start() { docker rm -fv obsw-x >/dev/null 2>&1; case $1 in mysql*) unset MARIA; docker run -d --name obsw-x -e MYSQL_ROOT_PASSWORD=root -e MYSQL_DATABASE=t -p 33073:3306 $1 >/dev/null; C=mysql;; *) export MARIA=1; docker run -d --name obsw-x -e MARIADB_ROOT_PASSWORD=root -e MARIADB_DATABASE=t -p 33073:3306 $1 >/dev/null; C=mariadb;; esac
  export URL=mysql://root:root@127.0.0.1:33073/t; for i in $(seq 60); do sleep 2; docker exec obsw-x $C -h127.0.0.1 -uroot -proot -e 'select 1' t >/dev/null 2>&1 && break; done; sleep 3; }
for img in mysql:8.0 mysql:9.5 mariadb:11.8; do start $img; echo "#### $img"; p new MODE=install LABEL=$img
  for k in 1 2 3; do for b in new main; do p $b MODE=short LABEL=$b STREAM=s$b$k N=50000; docker exec obsw-x $C -uroot -proot t -e 'TRUNCATE rullst_outbox' 2>/dev/null; done; done
  p old MODE=short LABEL=old STREAM=sold N=50000; docker exec obsw-x $C -uroot -proot t -e 'TRUNCATE rullst_outbox' 2>/dev/null
  p new MODE=sweep LABEL=new-8-claims STREAM=wn8 N=20000 C=8; p main MODE=sweep LABEL=main-8-claims STREAM=wm8 N=20000 C=8
  docker exec obsw-x $C -uroot -proot t -e 'TRUNCATE rullst_outbox' 2>/dev/null
  for q in 1 2 3; do p new MODE=perf LABEL=small-new STREAM=small; p main MODE=perf LABEL=small-main STREAM=small; done
  i=0; for q in 1 2 3 4 5; do for m in "new v130" "new new"; do set -- $m; i=$((i+1)); S=mx$i
    p new MODE=seed STREAM=$S N=1500; b0=$(p new MODE=dead)
    p $1 MODE=work LABEL=$1-a STREAM=$S W=8 IDS=/tmp/ia > /tmp/oa & p $2 MODE=work LABEL=$2-b STREAM=$S W=8 IDS=/tmp/ib > /tmp/ob; wait
    b1=$(p new MODE=dead)
    echo "MIX $1+$2 | $(cat /tmp/oa) | $(cat /tmp/ob) | dup $(cat /tmp/ia /tmp/ib | sort | uniq -d | wc -l) | $(p new MODE=check STREAM=$S) | deadlocks $(( ${b1##* } - ${b0##* } ))"
  done; done
done; docker rm -fv obsw-x >/dev/null
echo "== tests, new"
cargo fmt --all --check || r=1
cargo clippy $F --all-targets -- -D warnings 2>&1 | grep -v zz_rv | grep -A8 "^error\|^warning"
cargo test $F --no-fail-fast --lib --test outbox_claim_order_test --test outbox_transaction_test --test outbox_bounds_test --test matrix_mysql --test matrix_mariadb || r=1
cargo test -p rullst-orm --all-features --test outbox_claim_postgres_test || r=1
echo "== new tests on b46f29c75"
cp rullst-orm/tests/outbox_claims/*.rs /tmp/wold/rullst-orm/tests/outbox_claims/
(cd /tmp/wold && CARGO_TARGET_DIR=/tmp/t-old cargo test $F --test matrix_mysql 2>&1 | grep "panicked\|test result\|ended" -A1) 
exit $r
