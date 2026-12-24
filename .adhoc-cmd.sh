docker run -d --name ma -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=1 -e MARIADB_DATABASE=c -p 3307:3306 mariadb:11.4 >/dev/null
docker run -d --name mb -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=1 -e MARIADB_DATABASE=c -p 3308:3306 mariadb:11.8 >/dev/null
W=$PWD; cargo build --quiet -p cargo-rullst; cd ..; $W/target/debug/rullst new rt --default --database mariadb --vcs none >/dev/null; cd rt; $W/target/debug/rullst auth >/dev/null; $W/target/debug/rullst make:chat; $W/target/debug/rullst make:chat-session >/dev/null; cat Cargo.toml | grep rullst; cp $W/Cargo.lock .
for p in 3307 3308; do DATABASE_URL=mysql://root@127.0.0.1:$p/c CARGO_TARGET_DIR=$W/target cargo run --quiet -- db:migrate; done
for m in ma mb; do docker exec $m mariadb c -e "SELECT VERSION(); SHOW TABLES; SHOW CREATE TABLE realtime_chat_members\G"; done
