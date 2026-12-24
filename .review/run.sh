exec 2>&1
W=$PWD; export RULLST_DISABLE_UPDATE_CHECK=1 NO_COLOR=1 CARGO_TARGET_DIR=$W/target; cargo fetch --locked >/dev/null
cargo build -q -p cargo-rullst --bin rullst; cp target/debug/rullst /tmp/rl; mkdir -p $W/gen
new(){ rm -rf $W/gen/$1; (cd $W; /tmp/rl new $W/gen/$1 --default --skip-initial-migration --vcs none --database $2 >/dev/null </dev/null); cd $W/gen/$1; cp $W/Cargo.lock .; grep "^rullst" Cargo.toml; }
mig(){ cargo run -q --offline -- db:migrate >m.out 2>&1; echo "[$1] migrate rc=$?"; grep -E "^error|^Migrat|Nothing|rror:|panicked|Applied" m.out | cut -c1-220 | head -${2:-12}; }
go(){ n=$1; mode=$2; shift 2; new $n sqlite; cp $W/.review/own.rs src/migrations/mod.rs; cp $W/.review/plugin.rs src/migrations/; for c in "$@"; do echo "--- $n/$mode: $c"; /tmp/rl $c </dev/null >o 2>&1; echo "rc=$?"; python3 $W/.review/robot.py o $mode | sed -n '/get_migrations/,$p'; done; mig $n; mig "$n again" 2; for c in "$@"; do /tmp/rl $c </dev/null >o 2>&1; echo "2nd $c rc=$? $(grep -A1 -m1 '^error' o | tr '\n' ' ' | cut -c1-200)"; done; ls src/migrations; }
go mig literal "make:migration create_logs"
go mig2 comma "make:migration create_logs"
go auth comma auth
go oauth comma auth "make:oauth google"
go billing comma make:billing
echo "######## duplicates"
U=m20260601000000_create_users_table; S='pub fn get_migrations() -> Vec<Box<dyn rullst::db::schema::Migration>> {'
new alias sqlite; printf "pub mod $U;\nuse $U::MigrationImpl as Users;\n\n$S\n    vec![Box::new(Users)]\n}\n" > src/migrations/mod.rs; /tmp/rl make:migration create_logs </dev/null >/dev/null; mig "alias fresh db"
new alias2 sqlite; printf "pub mod $U;\nuse $U::MigrationImpl as Users;\n\n$S\n    vec![Box::new(Users)]\n}\n" > src/migrations/mod.rs; mig "alias before"; /tmp/rl make:migration create_logs </dev/null >/dev/null; mig "alias existing db"
echo "######## glob import"
new glob sqlite; mkdir src/shop; /tmp/rl make:migration create_goods </dev/null >/dev/null; M=$(basename src/migrations/*goods.rs .rs); mv src/migrations/$M.rs src/shop/; echo "pub mod $M;" > src/shop/mod.rs; sed -i '0,/^pub mod migrations;/s//pub mod migrations;\npub mod shop;/' src/main.rs; printf "use crate::shop::*;\npub mod $U;\n\n$S\n    vec![\n        Box::new($U::MigrationImpl),\n        Box::new($M::MigrationImpl),\n    ]\n}\n" > src/migrations/mod.rs; cargo check -q --offline && echo "compiles before"; /tmp/rl make:migration create_logs </dev/null | tail -2; echo "rc=${PIPESTATUS[0]}"; cat src/migrations/mod.rs; mig glob
echo "######## turso own"
T=m20260829000000_create_users_table; new tur turso; echo 'pub fn migrations() -> Result<Vec<rullst_orm::polyglot::TursoMigration>, rullst_orm::polyglot::PolyglotError> { Ok(vec![]) }' > src/migrations/plugin.rs; printf "pub mod $T;\npub mod plugin;\n\npub fn get_migrations() -> Result<Vec<rullst_orm::polyglot::TursoMigration>, rullst_orm::polyglot::PolyglotError> {\n    let mut all = vec![\n        $T::migration()?,\n    ];\n    all.extend(plugin::migrations()?);\n    Ok(all)\n}\n" > src/migrations/mod.rs; /tmp/rl make:migration create_logs </dev/null >o 2>&1; echo "rc=$?"; python3 $W/.review/robot.py o comma | tail -9; mig turso
