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

cat > $T/follow.py <<'P'
import re,sys
t=open('out').read(); p='src/migrations/mod.rs'; L=open(p).read().split('\n')
t=t[t.index('in this order:'):].split('\n')[1:]
steps=[]
for l in t:
    b=l.strip()
    if b.startswith('- '): steps.append([b[2:],[]])
    elif b.startswith('Docs') or not b: break
    else: steps[-1][1].append(b)
for h,c in steps:
    print('STEP',h,c); n=re.search(r'on line (\d+)',h)
    if h.startswith('After the declaration'): L[int(n[1]):int(n[1])]=c
    elif h.startswith('After'):
        a=h.split('`')[1]; i=int(n[1])-1; k=L[i].rfind(a)+len(a); assert k>=len(a); L[i]=L[i][:k]+'\n'.join(c)+L[i][k:]
    else: sys.exit('unexpected '+h)
open(p,'w').write('\n'.join(L))
P
cat > $T/shop.rs <<'R'
pub mod m20260602000000_create_goods {
    use rullst::db::async_trait;
    use rullst::db::schema::{Migration, Schema};
    pub struct MigrationImpl;
    #[async_trait]
    impl Migration for MigrationImpl {
        fn name(&self) -> &'static str { "m20260602000000_create_goods" }
        async fn up(&self) -> Result<(), rullst::orm::Error> { Schema::create("goods", |t| { t.id(); }).await }
        async fn down(&self) -> Result<(), rullst::orm::Error> { Schema::drop_if_exists("goods").await }
    }
}
R
start() { cd $T; $B/new new $1 --default --database sqlite --vcs none --skip-initial-migration >/dev/null; cd $1; cp $W/Cargo.lock .; mv src/migrations/mod.rs m; }
migrate() { CARGO_TARGET_DIR=$W/target cargo run -q -- db:migrate 2>&1 | grep -E "Migrated|error|constraint"; echo "again:"; CARGO_TARGET_DIR=$W/target cargo run -q -- db:migrate 2>&1 | tail -1; }
SIG='pub fn get_migrations() -> Vec<Box<dyn rullst::db::schema::Migration>> {'; U=m20260601000000_create_users_table
echo "=== glob import"; start glob; cp $T/shop.rs src/shop.rs; sed -i '0,/^pub mod migrations;/s//pub mod migrations;\npub mod shop;/' src/main.rs; grep -n "^pub mod\|^mod" src/main.rs
printf "use crate::shop::*;\npub mod $U;\n\n$SIG\n    vec![Box::new($U::MigrationImpl), Box::new(m20260602000000_create_goods::MigrationImpl)]\n}\n" > src/migrations/mod.rs
$B/new make:migration create_logs > out 2>&1; echo "exit $?"; cat src/migrations/mod.rs; migrate
echo "=== alias"; start alias
printf "pub mod $U;\nuse $U::MigrationImpl as Users;\n\n$SIG\n    vec![Box::new(Users)]\n}\n" > src/migrations/mod.rs
$B/new make:migration create_logs > out 2>&1; echo "exit $?"; grep -A3 Check out; cat src/migrations/mod.rs; migrate
echo "=== function"; start func
printf "pub mod $U;\n\nfn users() -> Box<dyn rullst::db::schema::Migration> {\n    Box::new($U::MigrationImpl)\n}\n\n$SIG\n    vec![users()]\n}\n" > src/migrations/mod.rs
$B/new make:migration create_logs > out 2>&1; echo "exit $?"; migrate
for form in one multi; do echo "=== own body $form, auth, oauth, billing: steps followed word for word"; start own$form
 if [ $form = one ]; then LIST="vec![Box::new($U::MigrationImpl)]"; else LIST="vec![\n        Box::new($U::MigrationImpl),\n    ]"; fi
 printf "pub mod $U;\n\n$SIG\n    let mut all: Vec<Box<dyn rullst::db::schema::Migration>> = $LIST;\n    all.extend(vec![]);\n    all\n}\n" > src/migrations/mod.rs
 for c in "auth" "make:oauth google" "make:billing" "make:migration create_logs"; do $B/new $c > out 2>&1; echo "$c exit $?"; python3 $T/follow.py || cat out; done
 cat src/migrations/mod.rs; migrate; done
true
