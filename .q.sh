set +e
export CARGO_PROFILE_DEV_DEBUG=0
git worktree add -q --detach /tmp/old 3ac7363f6; mkdir -p /tmp/old/rullst-capital/examples; sed 's/rullst_orm::__settle_on_release(AnyPoolOptions::new())/AnyPoolOptions::new()/' rullst-capital/examples/zz_load.rs > /tmp/old/rullst-capital/examples/zz_load.rs
for r in $PWD /tmp/old; do python3 - $r <<'P'
import sys
p=sys.argv[1]+'/rullst-capital/src/sql_conflict.rs'; s=open(p).read()
a='        attempts += 1;\n    }'; assert a in s
s=s.replace(a,'        attempts += 1;\n        eprintln!("ATTEMPT {attempts} {}", std::any::type_name::<T>().rsplit("::").next().unwrap_or(""));\n    }'); open(p,'w').write(s)
P
done
F="-q -p rullst-capital --features quota-sql,webhook-sql,axum --example zz_load"
CARGO_TARGET_DIR=/tmp/t1 cargo build $F 2>&1 | grep -E "^error" -A9; (cd /tmp/old && CARGO_TARGET_DIR=/tmp/t2 cargo build $F 2>&1 | grep -E "^error" -A9)
i=0; for image in mariadb:11.8 mariadb:11.4 mysql:8.4; do i=$((i+1)); X=; [ $i = 3 ] && X=--mysqlx=0; docker run -q -d --network host --name db$i -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=1 -e MARIADB_DATABASE=load -e MYSQL_ALLOW_EMPTY_PASSWORD=1 -e MYSQL_DATABASE=load $image --port=330$i --max-connections=2000 --max-connect-errors=100000000 $X >/dev/null; done
sleep 50
i=0; for image in mariadb:11.8 mariadb:11.4 mysql:8.4; do i=$((i+1)); export URL=mysql://root@127.0.0.1:330$i/load
for r in 1 2 3; do for v in 1 2; do for w in quota webhook; do echo "## $image $([ $v = 1 ] && echo NOW || echo REVIEWED) $w"
KIND=mysql SECS=8 POOLS=16 MODES=plain WHAT=$w timeout -k 5 100 /tmp/t$v/debug/examples/zz_load > /tmp/o 2>&1; grep ATTEMPT /tmp/o | sort | uniq -c | sort -k4,4 -k3n | tr '\n' ';'; echo; grep -vE "ATTEMPT" /tmp/o | cut -c1-230; done; done; done
echo "## $image kill"; KIND=mysql SECS=8 POOLS=16,5 MODES=kill,cancel WHAT=quota,webhook timeout -k 5 200 /tmp/t1/debug/examples/zz_load 2>&1 | grep -v ATTEMPT | cut -c1-230
done; exit 0
