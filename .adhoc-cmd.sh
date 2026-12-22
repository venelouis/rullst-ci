set +e; r=0
export RULLST_REQUIRE_TESTCONTAINERS=1
F="-p rullst-orm --features drivers-all"
cargo fmt --all --check || r=1
cargo clippy -p rullst-orm -p rullst-orm-macros --all-features --all-targets -- -D warnings || r=1
cargo clippy $F --all-targets -- -D warnings || r=1
cargo test $F --no-fail-fast || r=1
cargo test -p rullst-orm --no-default-features --features strict-sqlite --test matrix_sqlite || r=1
cargo test -p rullst-orm --all-features --no-fail-fast --test ended_transactions_postgres --lib || r=1
cargo test -p rullst-orm-macros --no-fail-fast || r=1
python3 .github/public-api.py --check rullst-orm || r=1
# An application with SQLx's `macros` (which turns on `offline`) compiles unchanged.
W=$PWD; mkdir -p /tmp/app/src; cat > /tmp/app/Cargo.toml <<T
[package]
name = "app"
version = "0.1.0"
edition = "2024"
[dependencies]
rullst-orm = { path = "$W/rullst-orm", features = ["drivers-all"] }
sqlx = { version = "=0.9.1", features = ["macros", "runtime-tokio", "sqlite"] }
tokio = { version = "1", features = ["full"] }
[workspace]
T
cat > /tmp/app/src/main.rs <<'T'
use rullst_orm::{dispatch_executor, execute_query, Error, Orm};
async fn work() -> Result<i64, Error> {
    execute_query!(sqlx::query("CREATE TABLE t (n INTEGER)"), execute, pool)?;
    let n = 3_i64;
    execute_query!(sqlx::query("INSERT INTO t VALUES (?)").bind(n), execute, pool)?;
    let pool = 1;
    let _ = pool;
    let row = execute_query!(sqlx::query_as::<_, (i64,)>("SELECT n FROM t"), fetch_one, read_pool)?;
    let query = sqlx::query_scalar::<_, i64>("SELECT n FROM t");
    let same: Option<i64> = dispatch_executor!(read_pool, |e| { query.fetch_optional(e).await })?;
    assert_eq!(Some(row.0), same);
    Ok(row.0)
}
#[tokio::main]
async fn main() {
    Orm::init("sqlite::memory:").await.unwrap();
    Orm::set_strict_transactions(true);
    let n = Orm::transaction(|_| Box::pin(work())).await.unwrap();
    println!("APP OK {n}");
}
T
cp Cargo.lock /tmp/app/; (cd /tmp/app && CARGO_TARGET_DIR=$W/target cargo run && cargo tree -e features -i sqlx-core 2>/dev/null | grep -m1 offline) || r=1
# Mutants of the new check.
f=rullst-orm/src/transaction_health.rs; cp $f /tmp/keep.rs
mut() { python3 - "$1" "$2" <<'PY'
import sys
p='rullst-orm/src/transaction_health.rs'; s=open(p).read(); assert s.count(sys.argv[1])==1,sys.argv[1]; open(p,'w').write(s.replace(sys.argv[1],sys.argv[2]))
PY
  if cargo test -p rullst-orm --all-features --test ended_transactions_postgres >/tmp/m.log 2>&1 && cargo test $F --test strict_transaction_statements_test --test driver_contract_sqlite >/tmp/m.log 2>&1; then echo "MUTANT SURVIVED $1"; r=1; else echo "mutant caught $1"; fi; cp /tmp/keep.rs $f; }
mut 'health.0.unread.store(true' 'health.0.unread.store(false'
mut 'if driver != "postgres" {
        return probe(' 'if true {
        return probe('
mut '&& self.0.unread.load(Ordering::Acquire)' '&& !self.0.unread.load(Ordering::Acquire)'
mut '            && is_strict()
' ''
exit $r
