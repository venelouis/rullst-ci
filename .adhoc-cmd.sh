set +e
F="-p rullst-orm --features drivers-all"
bin() { ls -t $1/debug/build/rullst-orm/*/out/zz_rv-* $1/debug/deps/zz_rv-* 2>/dev/null | grep -v '\.d$' | head -1; }
git fetch -q --depth 1 https://github.com/Rullst/Rullst 0b626f448a00de7ee2639226c51a9b329ee0cf27 && git worktree add -q /tmp/wmain FETCH_HEAD
for d in "$PWD new" "/tmp/wmain main"; do set -- $d
  cp rullst-orm/tests/zz_rv.rs $1/rullst-orm/tests/ 2>/dev/null
  (cd $1 && CARGO_TARGET_DIR=/tmp/t-$2 cargo test $F --test zz_rv --no-run 2>&1 | tail -4); cp $(bin /tmp/t-$2) /tmp/$2 || exit 1; done
p() { b=$1; shift; env "$@" /tmp/$b --nocapture 2>&1 | grep -E '^(INSTALL|WORK|CHECK|DEADLOCKS|EXPIRE|STARVE|AHEAD|SWEEP|PERF|LOCKS|  claim)|panicked|rror' ; }
start() { docker rm -fv rvod-x >/dev/null 2>&1; case $1 in mysql*) unset MARIA; docker run -d --name rvod-x -e MYSQL_ROOT_PASSWORD=root -e MYSQL_DATABASE=t -p 33073:3306 $1 >/dev/null; C=mysql;; *) export MARIA=1; docker run -d --name rvod-x -e MARIADB_ROOT_PASSWORD=root -e MARIADB_DATABASE=t -p 33073:3306 $1 >/dev/null; C=mariadb;; esac
  export URL=mysql://root:root@127.0.0.1:33073/t; for i in $(seq 60); do sleep 2; docker exec rvod-x $C -h127.0.0.1 -uroot -proot -e 'select 1' t >/dev/null 2>&1 && break; done; sleep 3; }
for img in mysql:8.0 mariadb:11.8; do start $img; echo "#### $img"
  p new MODE=install LABEL=$img
  p new MODE=starve LABEL=new STREAM=sn; p main MODE=starve LABEL=main STREAM=sm
  for n in 5000 50000; do p new MODE=sweep LABEL=new STREAM=wn$n N=$n; p main MODE=sweep LABEL=main STREAM=wm$n N=$n; done
  p new MODE=sweep LABEL=new-8-claims STREAM=wn8 N=20000 C=8
  docker exec rvod-x $C -uroot -proot t -e 'TRUNCATE rullst_outbox' 2>/dev/null
  for r in 1 2 3; do p new MODE=perf LABEL=small-new STREAM=small; p main MODE=perf LABEL=small-main STREAM=small; done
  p new MODE=seed STREAM=big N=100000
  docker exec rvod-x $C -uroot -proot t -e "UPDATE rullst_outbox SET status='delivered', attempts=1 WHERE stream='big'; ANALYZE TABLE rullst_outbox" 2>/dev/null | tail -1
  for r in 1 2 3; do p new MODE=perf LABEL=100k-new STREAM=big; p main MODE=perf LABEL=100k-main STREAM=big; done
done
for img in mysql:8.0.13 mysql:8.0.19 mysql:8.4 mysql:9.5 mariadb:10.6 mariadb:11.4 mariadb:12.1; do start $img; echo "#### $img"
  p new MODE=install LABEL=$img; p new MODE=seed STREAM=v N=1500; p new MODE=work LABEL=new STREAM=v W=16; p new MODE=check STREAM=v
  p new MODE=dead; p new MODE=locks LABEL=$img STREAM=lk | grep 'window 512'
  p new MODE=seed STREAM=big N=30000; docker exec rvod-x $C -uroot -proot t -e "UPDATE rullst_outbox SET status='delivered', attempts=1 WHERE stream='big'; ANALYZE TABLE rullst_outbox" >/dev/null 2>&1
  p new MODE=perf LABEL=30k-new STREAM=big;  p main MODE=perf LABEL=30k-main STREAM=big
done
docker rm -fv rvod-x >/dev/null
