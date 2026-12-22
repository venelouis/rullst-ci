set +e
F="-p rullst-orm --features drivers-all"
MAIN=84ee8488a42616f91393f1dc05da6f52676aa997
bin() { ls -t $1/debug/build/rullst-orm/*/out/zz_rr-* $1/debug/deps/zz_rr-* 2>/dev/null | grep -v '\.d$' | head -1; }
build() { cp rullst-orm/tests/zz_rr.rs $1/rullst-orm/tests/ 2>/dev/null; (cd $1 && CARGO_TARGET_DIR=/tmp/t-$2 cargo test $F --test zz_rr --no-run 2>&1 | grep -E '^error|^  -->|Finished'); cp $(bin /tmp/t-$2) /tmp/$2 || exit 1; }
wt() { git fetch -q --depth 1 https://github.com/Rullst/Rullst $1 && git worktree add -q $2 FETCH_HEAD; }
p() { b=$1; shift; env "$@" timeout -k 5 300 /tmp/$b --nocapture 2>&1 | grep -E '^(INSTALL|WORK|CHECK|DEADLOCKS|EXPIRE|SWEEP|LEASE|WINDOW|STORM|LATE|LOCKS|  claim)|panicked|rror' ; [ ${PIPESTATUS[0]} -ge 124 ] && echo "TIMEOUT $b $*"; }
start() { docker rm -fv rvod-x >/dev/null 2>&1; case $1 in mysql*) unset MARIA; docker run -d --name rvod-x -e MYSQL_ROOT_PASSWORD=root -e MYSQL_DATABASE=t -p 33073:3306 $1 >/dev/null 2>&1; C=mysql;; *) export MARIA=1; docker run -d --name rvod-x -e MARIADB_ROOT_PASSWORD=root -e MARIADB_DATABASE=t -p 33073:3306 $1 >/dev/null 2>&1; C=mariadb;; esac
  export URL=mysql://root:root@127.0.0.1:33073/t; for i in $(seq 60); do sleep 2; docker exec rvod-x $C -h127.0.0.1 -uroot -proot -e 'select 1' t >/dev/null 2>&1 && break; done; sleep 3; echo "#### $1"; p ${I:-new} MODE=install; }
trunc() { docker exec rvod-x $C -uroot -proot t -e 'TRUNCATE rullst_outbox' 2>/dev/null; }
export TESTCONTAINERS_RYUK_DISABLED=true
f=rullst-orm/src/outbox; cp -r $f /tmp/keep
sub() { python3 - "$1" "$2" "$3" <<'P'
import sys; p='rullst-orm/src/outbox/'+sys.argv[1]; t=open(p).read(); assert t.count(sys.argv[2])==1,t.count(sys.argv[2]); open(p,'w').write(t.replace(sys.argv[2],sys.argv[3]))
P
}
keep() { rm -r $f; cp -r /tmp/keep $f; find $f -name '*.rs' -exec touch {} +; }
matrix() { echo "== matrix: $1"; RULLST_REQUIRE_TESTCONTAINERS=true cargo test -p rullst-orm --features drivers-all --no-fail-fast --test matrix_mysql --test matrix_mariadb -- --test-threads=1 2>&1 | grep -E '^error\[|panicked|^test test'; }
build $PWD head
sub claim_mysql.rs ' AND stream = ? AND attempts >= ? AND (status' ' AND stream = ? AND attempts >= -1 * ? AND (status'; build $PWD noattempts; keep
sub claim_mysql.rs "OR (status = 'processing' AND claim_expires_at_epoch <= ?))\"," "OR (status = 'processing' AND claim_expires_at_epoch <= ? + 99999999999))\","; build $PWD nolease; matrix "live lease not checked again"; keep
sub claim_mysql.rs 'let mut transaction = Orm::begin_transaction().await?;
            let now = self.clock.now();' 'let mut transaction = Orm::begin_transaction().await?;
            let now = self.clock.started;'; build $PWD start; keep
sub claim_mysql.rs '        let mut moved = 0;' '        if !ids.is_empty() { return Ok(0); }
        let mut moved = 0;'; matrix "dead_letter Ok(0)"; keep
export I=head
for img in mysql:8.0 mariadb:11.8; do start $img
  for b in head noattempts nolease; do p $b MODE=window LABEL=$b STREAM=w$b | grep sweepers; trunc; done
  for b in head start; do p $b MODE=late LABEL=$b STREAM=l$b; trunc; done
done; docker rm -fv rvod-x >/dev/null
