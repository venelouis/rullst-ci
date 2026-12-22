set +e
F="-p rullst-orm --features drivers-all"
bin() { ls -t $1/debug/build/rullst-orm/*/out/zz_rv-* $1/debug/deps/zz_rv-* 2>/dev/null | grep -v '\.d$' | head -1; }
git fetch -q --depth 1 https://github.com/Rullst/Rullst refs/tags/v13.0.0:refs/tags/v13.0.0 && git worktree add -q /tmp/w13 v13.0.0
git fetch -q --depth 1 https://github.com/Rullst/Rullst 0b626f448a00de7ee2639226c51a9b329ee0cf27 && git worktree add -q /tmp/wmain FETCH_HEAD
for d in "$PWD new" "/tmp/w13 v130" "/tmp/wmain main"; do set -- $d
  cp rullst-orm/tests/zz_rv.rs $1/rullst-orm/tests/ 2>/dev/null
  (cd $1 && CARGO_TARGET_DIR=/tmp/t-$2 cargo test $F --test zz_rv --no-run 2>&1 | tail -4); cp $(bin /tmp/t-$2) /tmp/$2 || exit 1; done
docker run -d --name rvod-my -e MYSQL_ROOT_PASSWORD=root -e MYSQL_DATABASE=t -p 33071:3306 mysql:8.0 >/dev/null
docker run -d --name rvod-ma -e MARIADB_ROOT_PASSWORD=root -e MARIADB_DATABASE=t -p 33072:3306 mariadb:11.8 >/dev/null
sleep 45
use() { if [ $1 = my ]; then unset MARIA; export URL=mysql://root:root@127.0.0.1:33071/t; else export MARIA=1 URL=mysql://root:root@127.0.0.1:33072/t; fi; D=$1; }
p() { b=$1; shift; env "$@" /tmp/$b --nocapture 2>&1 | grep -E '^(INSTALL|WORK|CHECK|DEADLOCKS|EXPIRE|STARVE|AHEAD|SWEEP|PERF|LOCKS|  claim)|panicked|rror' ; }
for d in my ma; do use $d
  p new MODE=install LABEL=$d
  echo "== locks $d"; p new MODE=locks LABEL=$d STREAM=lk
  echo "== mixed versions $d"
  i=0
  for r in 1 2 3 4 5; do for m in "v130 v130" "new v130" "main v130" "new main" "new new"; do set -- $m; i=$((i+1)); S=mx$i
    p new MODE=seed STREAM=$S N=1500; b0=$(p new MODE=dead); t0=$(date +%s%N)
    p $1 MODE=work LABEL=$1-a STREAM=$S W=8 IDS=/tmp/ia > /tmp/oa & p $2 MODE=work LABEL=$2-b STREAM=$S W=8 IDS=/tmp/ib > /tmp/ob; wait
    t1=$(date +%s%N); b1=$(p new MODE=dead)
    echo "MIX $d $1+$2 | $(cat /tmp/oa) | $(cat /tmp/ob) | dup $(cat /tmp/ia /tmp/ib | sort | uniq -d | wc -l) | $(p new MODE=check STREAM=$S) | deadlocks $(( ${b1##* } - ${b0##* } )) | $(( (t1-t0)/1000000 )) ms"
  done; done
  echo "== expiry $d"; for r in 1 2; do p new MODE=expire LABEL=$d-new STREAM=ex$r; done; p main MODE=expire LABEL=$d-main STREAM=exm
  echo "== crash $d"; p new MODE=seed STREAM=cr N=3000
  for k in $(seq 12); do env MODE=work LABEL=k$k STREAM=cr W=16 LEASE=2 HOLD_MS=10 timeout -s KILL 0.$((RANDOM%7+2)) /tmp/new --nocapture >/dev/null 2>&1; done
  p new MODE=check LABEL=after-kills STREAM=cr; sleep 3; p new MODE=work LABEL=final STREAM=cr LEASE=60; p new MODE=check LABEL=final STREAM=cr
done
