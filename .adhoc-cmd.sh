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
wt refs/tags/v13.0.0 /tmp/w13; wt $MAIN /tmp/wmain; build $PWD new; build /tmp/w13 v130; build /tmp/wmain main
for img in mysql:8.0 mariadb:11.8; do start $img; k=0
  st() { k=$((k+1)); docker exec rvod-x $C -uroot -proot t -e "TRUNCATE rullst_outbox; SET SESSION cte_max_recursion_depth=100000" >/dev/null 2>&1; p new MODE=seed STREAM=st$k N=20000; docker exec rvod-x $C -uroot -proot t -e "UPDATE rullst_outbox SET attempts=9 WHERE stream='st$k'" 2>/dev/null; }
  for r in 1 2 3; do st; p new MODE=storm LABEL=new STREAM=st$k W=16 C=8; done
  # 13.0.0 workers with limit 100 beside the storm: ack_lost must be 0
  for r in 1 2 3; do st; p v130 MODE=work LABEL=v130-live STREAM=st$k W=4 LEASE=600 HOLD_MS=15 > /tmp/ov & p new MODE=storm LABEL=new+v130 STREAM=st$k W=8 C=8; wait; cat /tmp/ov; done
  i=0; for r in 1 2 3; do for m in "new v130" "new main" "new new"; do set -- $m; i=$((i+1)); S=mx$i
    p new MODE=seed STREAM=$S N=1500; b0=$(p new MODE=dead); t0=$(date +%s%N)
    p $1 MODE=work LABEL=$1-a STREAM=$S W=8 IDS=/tmp/ia > /tmp/oa & p $2 MODE=work LABEL=$2-b STREAM=$S W=8 IDS=/tmp/ib > /tmp/ob; wait
    t1=$(date +%s%N); b1=$(p new MODE=dead)
    echo "MIX $1+$2 | $(cat /tmp/oa) | $(cat /tmp/ob) | dup $(cat /tmp/ia /tmp/ib | sort | uniq -d | wc -l) | $(p new MODE=check STREAM=$S) | deadlocks $(( ${b1##* } - ${b0##* } )) | $(( (t1-t0)/1000000 )) ms"
  done; done
  for r in 1 2; do p new MODE=expire LABEL=new STREAM=ex$r; done
  p new MODE=seed STREAM=cr N=3000
  for q in $(seq 12); do env MODE=work LABEL=k$q STREAM=cr W=16 LEASE=2 HOLD_MS=10 timeout -s KILL 0.$((RANDOM%7+2)) /tmp/new --nocapture >/dev/null 2>&1; done
  sleep 3; p new MODE=work LABEL=final STREAM=cr; p new MODE=check LABEL=after-kills STREAM=cr
done; docker rm -fv rvod-x >/dev/null
echo "#### postgres:18"; docker run -d --name rvod-pg -e POSTGRES_PASSWORD=root -p 33074:5432 postgres:18 >/dev/null 2>&1; sleep 15
for db in pg sqlite; do [ $db = pg ] && export URL=postgres://postgres:root@127.0.0.1:33074/postgres || export URL="sqlite:///tmp/rr.db?mode=rwc"; echo "== $db"
  p new MODE=install; for b in main new; do p $b MODE=late LABEL=$b STREAM=la$b; done
  for r in 1 2 3; do p new MODE=expire LABEL=new STREAM=ex$r; done; p main MODE=expire LABEL=main STREAM=exm
  for r in 1 2; do p new MODE=seed STREAM=d$r N=1500; p new MODE=work LABEL=drain STREAM=d$r; p new MODE=check STREAM=d$r; done
done; docker rm -fv rvod-pg >/dev/null
