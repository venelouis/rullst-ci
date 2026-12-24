set +e
W=$PWD; S=$W/target/debug/rullst; cd ..; T=$PWD/t; mkdir t bin; export RULLST_DISABLE_UPDATE_CHECK=1
(cd $W; cargo build -q -p cargo-rullst) ; cp $S bin/new
cd $W; git fetch -q origin main; git worktree add -q ../rc2 ac882187 || { git fetch -q --depth 1 https://github.com/Rullst/Rullst ac882187; git worktree add -q ../rc2 ac882187; }
git fetch -q --depth 1 https://github.com/Rullst/Rullst fix/v13-1-cli-generators; git worktree add -q ../prev 7805c1334
for v in rc2 prev; do (cd ../$v; CARGO_TARGET_DIR=$PWD/target cargo build -q -p cargo-rullst; cp target/debug/rullst ../bin/$v); done; sha256sum ../bin/*
cd ..; cargo install cargo-rullst --version 13.0.0 --locked --root $PWD/v13 2>&1 | tail -1; cp v13/bin/rullst bin/v1300 || cp v13/bin/cargo-rullst bin/v1300; ls bin; B=$PWD/bin
norm() { sed -E 's/m2026[0-9]{10}/mSTAMP/g' "$1/src/migrations/mod.rs"; }
for old in v1300 rc2; do for db in sqlite turso; do for crlf in lf crlf; do
 p=$T/$old-$db-$crlf; mkdir -p $p; (cd $p; $B/$old new app --default --database $db --vcs none --skip-initial-migration >/dev/null 2>&1; cd app && $B/$old make:migration create_one >/dev/null 2>&1; sleep 1; $B/$old make:migration create_two > /dev/null 2>&1)
 [ $crlf = crlf ] && sed -i 's/$/\r/' $p/app/src/migrations/*.rs
 sed -i 's/^rullst\b.*13[^"]*".*/&/' $p/app/Cargo.toml
 for case in add delete; do for c in prev new; do cp -r $p/app $p/$c-$case; (cd $p/$c-$case; sed -i 's/13\.0\.0/13.1.0-rc.2/g' Cargo.toml; [ $case = delete ] && rm src/migrations/*create_one.rs; $B/$c make:migration create_three > out 2>&1 || cat out); done
 if [ "$(norm $p/prev-$case)" = "$(norm $p/new-$case)" ] && [ $(grep -c '^pub mod' $p/new-$case/src/migrations/mod.rs) -ge 2 ]; then echo "SAME $old $db $crlf $case $(grep -c '^pub mod' $p/new-$case/src/migrations/mod.rs) mods, $(grep -c $'\r' $p/new-$case/src/migrations/mod.rs) CR"; else echo "DIFF $old $db $crlf $case"; diff <(norm $p/prev-$case) <(norm $p/new-$case); fi
 done; done; done; done
head -20 $T/v1300-turso-lf/app/src/migrations/mod.rs; grep rullst $T/v1300-sqlite-lf/app/Cargo.toml
echo "=== own body, instructions followed by hand"
cd $T; $B/new new own --default --database sqlite --vcs none --skip-initial-migration >/dev/null; cd own
cat > src/migrations/plugin.rs <<'R'
use rullst::db::async_trait;
use rullst::db::schema::{Migration, Schema};
pub struct Plugin;
#[async_trait]
impl Migration for Plugin {
    fn name(&self) -> &'static str { "plugin_first" }
    async fn up(&self) -> Result<(), rullst::orm::Error> { Schema::create("plugins", |t| { t.id(); }).await }
    async fn down(&self) -> Result<(), rullst::orm::Error> { Schema::drop_if_exists("plugins").await }
}
pub fn migrations() -> Vec<Box<dyn Migration>> { vec![Box::new(Plugin)] }
R
python3 - <<'P'
import re
p='src/migrations/mod.rs'; s=open(p).read()
s='pub mod plugin;\n'+s
s=re.sub(r'\n    vec!\[(.*?)\]\n\}', lambda m:'\n    let mut all: Vec<Box<dyn rullst::db::schema::Migration>> = vec!['+m[1]+'];\n    all.extend(plugin::migrations());\n    all\n}', s, flags=re.S)
open(p,'w').write(s)
P
cat src/migrations/mod.rs; $B/new make:migration create_logs; echo "exit $?"
$B/prev --version; python3 - <<'P'
import glob,os
p='src/migrations/mod.rs'; s=open(p).read(); m=[os.path.basename(x)[:-3] for x in glob.glob('src/migrations/*create_logs.rs')][0]
u=[l for l in s.splitlines() if l.startswith('pub mod m2')][-1]
s=s.replace(u,u+f'\npub mod {m};'); k=u[8:-1]
s=s.replace(f'Box::new({k}::MigrationImpl)',f'Box::new({k}::MigrationImpl), Box::new({m}::MigrationImpl)')
open(p,'w').write(s)
P
cp $W/Cargo.lock .; CARGO_TARGET_DIR=$W/target cargo run -q -- db:migrate; echo "exit $?"
echo "=== edited list compiles and migrates"
cd $T; $B/new new lst --default --database sqlite --vcs none --skip-initial-migration >/dev/null; cd lst; cp ../own/src/migrations/plugin.rs src/migrations/
python3 - <<'P'
import re
p='src/migrations/mod.rs'; s=open(p).read()
s=s.replace('pub fn get','/// Ours.\npub fn get').replace('vec![','vec![\n        // Keep.\n        Box::new(plugin::Plugin),\n        ')
open(p,'w').write('pub mod plugin;\n'+s)
P
$B/new make:migration create_logs | tail -2; $B/new auth | tail -3; cat src/migrations/mod.rs; cp $W/Cargo.lock .; CARGO_TARGET_DIR=$W/target cargo run -q -- db:migrate; echo "exit $?"
true
