export CARGO_PROFILE_DEV_DEBUG=0; V=$1; IMAGE=$2; shift 2
git worktree add -q --detach /tmp/w $V 2>/dev/null || { git fetch -q https://github.com/Rullst/Rullst.git tag $V; git worktree add -q --detach /tmp/w $V; }
mkdir -p /tmp/w/rullst-auth/examples; cp rullst-auth/examples/zz_double.rs /tmp/w/rullst-auth/examples/
cd /tmp/w; git log --oneline -1
python3 - <<'PY'
p='rullst-auth/src/auth/session_registry/sql.rs'; s=open(p).read()
i=s.index("fn unavailable("); j=s.index("{\n",i)+2
s=s[:i]+s[i:j].replace("_:","error:")+'    eprintln!("CODE {}", error.to_string().split(\'\\n\').next().unwrap_or(""));\n'+s[j:]
open(p,'w').write(s)
PY
cargo build -q --locked -p rullst-auth --features session-registry-mysql --example zz_double 2>&1 | grep -E "^error" -A9
docker run -q -d --network host --name db -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=1 -e MARIADB_DATABASE=load -e MYSQL_ALLOW_EMPTY_PASSWORD=1 -e MYSQL_DATABASE=load $IMAGE --port=3301 "$@" >/dev/null; sleep 40
docker exec db sh -c '$(command -v mariadb || command -v mysql) -uroot -N -e "SELECT VERSION(); SHOW VARIABLES LIKE \"innodb_snapshot_isolation\"; SHOW VARIABLES LIKE \"%isolation\""' 2>/dev/null
URL=mysql://root@127.0.0.1:3301/load target/debug/examples/zz_double 2>/tmp/e; echo "exit $?"
awk '/^CELL/{c=$0} /^CODE/{n[c" "substr($0,1,90)]++} END{for(k in n)print n[k], k}' /tmp/e | sort -k2; exit 0
