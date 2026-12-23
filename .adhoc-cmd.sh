set +e; cd final-probe
docker run -d --name pg -e POSTGRES_PASSWORD=p -p 5433:5432 postgres:18 >/dev/null 2>&1
docker run -d --name ma -e MARIADB_ROOT_PASSWORD=p -e MARIADB_DATABASE=t -p 3308:3306 mariadb:11.8 --innodb-snapshot-isolation=OFF >/dev/null 2>&1
docker run -d --name mb -e MARIADB_ROOT_PASSWORD=p -e MARIADB_DATABASE=t -p 3309:3306 mariadb:11.4 >/dev/null 2>&1
sed "s/OLDV/13.0.0/" Cargo.toml.in > Cargo.toml; cargo test --no-run --test servers >/dev/null 2>&1
export PG=postgres://postgres:p@127.0.0.1:5433/postgres MY=mysql://root:p@127.0.0.1:3308/t MARIA=mysql://root:p@127.0.0.1:3309/t
cargo test --test servers capital -- --nocapture 2>&1 | grep -aE "^MIX quota|^test |panicked"; true
