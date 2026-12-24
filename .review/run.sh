exec 2>&1
W=$PWD; export RULLST_DISABLE_UPDATE_CHECK=1 NO_COLOR=1 CARGO_TARGET_DIR=$W/target; cargo fetch --locked >/dev/null 2>&1
cargo build -q -p cargo-rullst --bin rullst; cp target/debug/rullst /tmp/rl; mkdir -p $W/gen
new(){ rm -rf $W/gen/$1; (cd $W; /tmp/rl new $W/gen/$1 --default --skip-initial-migration --vcs none --database $2 >/dev/null </dev/null); cd $W/gen/$1; cp $W/Cargo.lock .; }
mig(){ cargo run -q --offline -- db:migrate >m.out 2>&1; echo "[$1] migrate rc=$?"; grep -E "^error|^Migrated|Nothing|rror:|panicked|Applied" m.out | cut -c1-200 | head -${2:-12}; }
go(){ n=$1; f=$2; shift 2; new $n sqlite; cp $W/.review/$f src/migrations/mod.rs; cp $W/.review/plugin.rs src/migrations/; for c in "$@"; do echo "--- $n $f: $c"; /tmp/rl $c </dev/null >o 2>&1; echo "rc=$?"; python3 $W/.review/robot.py o | sed -n '/let mut all/,/];/p'; done; mig $n; mig "$n again" 2; for c in "$@"; do /tmp/rl $c </dev/null >o 2>&1; echo "2nd $c rc=$? $(grep -A1 -m1 '^error' o | tr '\n' ' ' | cut -c1-150)"; done; ls src/migrations | tr '\n' ' '; echo; }
for f in own.rs own2.rs; do go mig $f "make:migration create_logs"; go auth $f auth "make:oauth google" make:mfa; go billing $f make:billing make:chat "make:model Post --migration"; done
echo "######## edited lists"
U=m20260601000000_create_users_table; S='pub fn get_migrations() -> Vec<Box<dyn rullst::db::schema::Migration>> {'
e(){ new $1 sqlite; printf "$2" > src/migrations/mod.rs; /tmp/rl make:migration create_logs </dev/null >o 2>&1; echo "== $1 rc=$?"; mig "$1 new database"; }
e alias "pub mod $U;\nuse $U::MigrationImpl as Users;\n\n$S\n    vec![Box::new(Users)]\n}\n"
e pathstr "#[path = \"$U.rs\"]\npub mod users;\n\n$S\n    vec![Box::new(users::MigrationImpl)]\n}\n"
new glob sqlite; mkdir src/shop; /tmp/rl make:migration create_goods </dev/null >/dev/null; M=$(basename src/migrations/*goods.rs .rs); mv src/migrations/$M.rs src/shop/; echo "pub mod $M;" > src/shop/mod.rs; sed -i '0,/^pub mod migrations;/s//pub mod migrations;\npub mod shop;/' src/main.rs; printf "use crate::shop::*;\npub mod $U;\n\n$S\n    vec![\n        Box::new($U::MigrationImpl),\n        Box::new($M::MigrationImpl),\n    ]\n}\n" > src/migrations/mod.rs; /tmp/rl make:migration create_logs </dev/null >/dev/null; echo "== glob rc=$?"; mig glob
T=m20260829000000_create_users_table; new tur turso; echo 'pub fn migrations() -> Result<Vec<rullst_orm::polyglot::TursoMigration>, rullst_orm::polyglot::PolyglotError> { Ok(vec![]) }' > src/migrations/plugin.rs; printf "pub mod $T;\npub mod plugin;\n\npub fn get_migrations() -> Result<Vec<rullst_orm::polyglot::TursoMigration>, rullst_orm::polyglot::PolyglotError> {\n    let mut all = vec![$T::migration()?];\n    all.extend(plugin::migrations()?);\n    Ok(all)\n}\n" > src/migrations/mod.rs; /tmp/rl make:migration create_logs </dev/null >o 2>&1; echo "== turso rc=$?"; python3 $W/.review/robot.py o | tail -6; mig turso
echo "######## ORM run_artisan_with_args"
A=$W/gen/ormapp; mkdir -p $A/src/migrations; cd $A; cp $W/Cargo.lock .
printf '[package]\nname = "ormapp"\nversion = "0.1.0"\nedition = "2024"\n[workspace]\n[dependencies]\nrullst-orm = { path = "%s/rullst-orm", features = ["strict-sqlite"] }\ntokio = { version = "1", features = ["full"] }\n' $W > Cargo.toml
cat > src/main.rs <<'R'
mod migrations;
#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    if args[1] != "make:migration" { rullst_orm::Orm::init("sqlite://db.sqlite?mode=rwc").await.unwrap(); }
    if let Err(error) = rullst_orm::schema::run_artisan_with_args(&args, migrations::get_migrations(), vec![]).await {
        eprintln!("ERROR {error}");
        std::process::exit(1);
    }
}
R
echo 'pub fn get_migrations() -> Vec<Box<dyn rullst_orm::schema::Migration>> { vec![] }' > src/migrations/mod.rs
r(){ cargo run -q --offline -- "$@"; echo "[$*] rc=$?"; }
b(){ sha256sum src/migrations/mod.rs | cut -c1-12; }
echo "-- stub written by hand"; b; r make:migration create_a; b
rm src/migrations/*; : > src/migrations/mod.rs; mv src/main.rs m; cat > src/main.rs <<'R'
#[tokio::main]
async fn main() {
    let args: Vec<String> = std::env::args().collect();
    if let Err(error) = rullst_orm::schema::run_artisan_with_args(&args, vec![], vec![]).await { eprintln!("ERROR {error}"); std::process::exit(1); }
}
R
echo "-- empty file"; r make:migration create_a; mv m src/main.rs; sleep 1.1
echo "-- unedited"; r make:migration create_b; r migrate; cargo fmt; echo "-- after cargo fmt"; sleep 1.1; r make:migration create_c; r migrate; cat src/migrations/mod.rs
echo "-- edited"; sed -i 's/    vec!\[/    \/\/ ours\n    vec![/' src/migrations/mod.rs; b; sleep 1.1; r make:migration create_d >o 2>&1; cat o; b
python3 - <<'P'
import re
s=open('o').read(); p='src/migrations/mod.rs'; m=open(p).read()
d,e=re.findall(r"`(pub mod [^`]+)`|`(Box::new[^`]+)`",s); m=m.replace("pub mod",d[0]+"\npub mod",1).replace("    ]\n","        "+e[1]+",\n    ]\n"); open(p,'w').write(m)
P
r migrate; r status
echo "-- syntax"; echo 'pub mod x' >> src/migrations/mod.rs; sleep 1.1; $CARGO_TARGET_DIR/debug/ormapp make:migration create_e; echo "rc=$?"; ls src/migrations | tr '\n' ' '
