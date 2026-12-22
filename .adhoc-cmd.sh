set +e
F="-p rullst-orm --features drivers-all"
MAIN=84ee8488a42616f91393f1dc05da6f52676aa997
bin() { ls -t $1/debug/build/rullst-orm/*/out/zz_rr-* $1/debug/deps/zz_rr-* 2>/dev/null | grep -v '\.d$' | head -1; }
build() { cp rullst-orm/tests/zz_rr.rs $1/rullst-orm/tests/ 2>/dev/null; (cd $1 && CARGO_TARGET_DIR=/tmp/t-$2 cargo test $F --test zz_rr --no-run 2>&1 | grep -E '^error|^  -->|Finished'); cp $(bin /tmp/t-$2) /tmp/$2 || exit 1; }
wt() { git fetch -q --depth 1 https://github.com/Rullst/Rullst $1 && git worktree add -q $2 FETCH_HEAD; }
p() { b=$1; shift; env "$@" timeout -k 5 300 /tmp/$b --nocapture 2>&1 | grep -E '^(INSTALL|WORK|CHECK|DEADLOCKS|EXPIRE|SWEEP|LEASE|WINDOW|STORM|LATE|LOCKS|  claim)|panicked|rror' ; [ ${PIPESTATUS[0]} -ge 124 ] && echo "TIMEOUT $b $*"; }
start() { docker rm -fv rvod-x >/dev/null 2>&1; case $1 in mysql*) unset MARIA; docker run -d --name rvod-x -e MYSQL_ROOT_PASSWORD=root -e MYSQL_DATABASE=t -p 33073:3306 $1 >/dev/null 2>&1; C=mysql;; *) export MARIA=1; docker run -d --name rvod-x -e MARIADB_ROOT_PASSWORD=root -e MARIADB_DATABASE=t -p 33073:3306 $1 >/dev/null 2>&1; C=mariadb;; esac
  export URL=mysql://root:root@127.0.0.1:33073/t; for i in $(seq 60); do sleep 2; docker exec rvod-x $C -h127.0.0.1 -uroot -proot -e 'select 1' t >/dev/null 2>&1 && break; done; sleep 3; echo "#### $1"; p new MODE=install; }
trunc() { docker exec rvod-x $C -uroot -proot t -e 'TRUNCATE rullst_outbox' 2>/dev/null; }
wt $MAIN /tmp/wmain; build $PWD new; build /tmp/wmain main
# variant: stop at the first statement that moves nothing
python3 - <<'P'
p='rullst-orm/src/outbox/claim_mysql.rs'; t=open(p).read()
a="            moved += padded(chunk, count)"; b="                .rows_affected();\n        }"
assert a in t and b in t
t=t.replace(a,"            let step = padded(chunk, count)").replace(b,"                .rows_affected();\n            if step == 0 { break; }\n            moved += step;\n        }")
open(p,'w').write(t)
P
build $PWD stop
for img in mysql:8.0 mysql:9.5 mariadb:11.8 mariadb:10.6; do start $img
  for r in 1 2; do for b in new main stop; do p $b MODE=lease LABEL=$b STREAM=l$b C=1 LEASE=5; trunc; done; done
  p new MODE=lease LABEL=new STREAM=l1 LEASE=1; trunc
  for r in 1 2 3; do for b in new main stop; do p $b MODE=lease LABEL=$b STREAM=m$b C=8 N=20000 LEASE=5; trunc; done; done
  for c in 1 8; do for b in new stop; do p $b MODE=window LABEL=$b STREAM=w$b$c C=$c; trunc; done; done
done
docker rm -fv rvod-x >/dev/null
