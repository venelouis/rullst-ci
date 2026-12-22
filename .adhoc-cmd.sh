docker run -d --name pg -e POSTGRES_PASSWORD=pw -e POSTGRES_DB=rv -p 5433:5432 postgres:16-alpine -c log_statement=all >/dev/null
docker run -d --name my -e MYSQL_ROOT_PASSWORD=pw -e MYSQL_DATABASE=rv -p 3307:3306 mysql:8.0 --general-log=1 --log-output=TABLE >/dev/null
docker run -d --name ma -e MARIADB_ROOT_PASSWORD=pw -e MARIADB_DATABASE=rv -p 3308:3306 mariadb:11.3 >/dev/null
docker run -d --name mb -e MARIADB_ROOT_PASSWORD=pw -e MARIADB_DATABASE=rv -p 3309:3306 mariadb:11.8 >/dev/null
b() { CARGO_TARGET_DIR=$PWD/target-$1 cargo test -p rullst-orm --features drivers-all --test review_defects --no-run 2>&1 | grep -E '^(error|warning: unused)|-->|Executable' -A6 | head -40; cp $(ls -t target-$1/debug/deps/review_defects-* target-$1/debug/build/rullst-orm/*/out/review_defects-* 2>/dev/null | grep -v '\.d$' | head -1) bin-$1; }
b head
git fetch -q --depth=1 origin 91d67a15007158c0b7b916129cf2294b6c6bb19e || true
rm -rf rullst-orm/src rullst-orm-macros/src
git checkout 91d67a15007158c0b7b916129cf2294b6c6bb19e -- rullst-orm/src rullst-orm-macros/src
sed -i '/HEADONLY/d' rullst-orm/tests/review_defects.rs
b base
for v in base head strict; do echo "######## $v"; if [ $v = strict ]; then export REVIEW_STRICT=1; cp bin-head bin-strict; fi
 for s in "sqlite|sqlite://$PWD/rv-$v.db?mode=rwc" "postgres|postgres://postgres:pw@127.0.0.1:5433/rv" "mysql|mysql://root:pw@127.0.0.1:3307/rv" "mariadb|mysql://root:pw@127.0.0.1:3308/rv" "mariadb|mysql://root:pw@127.0.0.1:3309/rv"; do
  echo "=== $v $s"; REVIEW_KIND=${s%%|*} REVIEW_DB_URL="${s#*|}" timeout 400 ./bin-$v --exact review --nocapture 2>&1 | grep -E '^RV|panicked|^[A-Za-z].*(Err|error)|test result' || true
 done; done
