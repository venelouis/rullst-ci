
set -e
cat >> rullst-connect/tests/challenge_sql_servers.rs <<'PROBE_EOF'
// ---- throwaway probe, never committed ----
mod probe_probe {
    use rullst_connect::challenge::{ChallengeDatabase, ChallengeError, ChallengeStore, LoginChallenge, SqlChallengeStore};
    use std::collections::BTreeMap;

    fn challenge(created_at: u64, expires_at: u64) -> LoginChallenge {
        LoginChallenge::new("google", "s1234567890123456789012345678901", Some("n1234567890123456789012345678901".to_string()), "v123456789012345678901234567890123456789012", None, created_at, expires_at).unwrap()
    }

    macro_rules! race { ($fn_name:ident, $db:ty) => {
    pub async fn $fn_name(pool: sqlx::Pool<$db>, name: &str) {
        // R1: 64 concurrent saves into a full replacing store of 20.
        let store = SqlChallengeStore::open(pool.clone(), 20).await.unwrap().replace_oldest_when_full();
        let mut errors: BTreeMap<String, usize> = BTreeMap::new();
        let (mut over, mut worst) = (0, 0u64);
        for round in 0..20u64 {
            sqlx::query("DELETE FROM rullst_connect_login_challenges").execute(&pool).await.unwrap();
            let mut originals = Vec::new();
            for index in 0..20u64 { originals.push(store.save(&challenge(100, 300 + index)).await.unwrap()); }
            let saves: Vec<_> = (0..64u64).map(|index| { let store = store.clone(); tokio::spawn(async move { store.save(&challenge(100, 600 + index)).await }) }).collect();
            let mut saved = Vec::new();
            for save in saves { match save.await.unwrap() { Ok(id) => saved.push(id), Err(error) => *errors.entry(format!("{error:?}")).or_default() += 1 } }
            let len = store.count().await.unwrap();
            if len > 20 { over += 1; worst = worst.max(len); }
            let mut alive_originals = 0;
            for id in &originals { if store.take(id, 200).await.is_ok() { alive_originals += 1; } }
            let mut alive_new = 0;
            for id in &saved { if store.take(id, 200).await.is_ok() { alive_new += 1; } }
            if round < 3 { println!("PROBE {name} r1 round {round}: saved ok={} len={len} originals alive={alive_originals} new alive={alive_new}", saved.len()); }
            assert_eq!(alive_originals + alive_new, len as usize, "every stored row is one issued challenge");
        }
        println!("PROBE {name} r1: rounds over limit={over}/20 worst len={worst} save errors={errors:?}");

        // R2: the oldest challenge is taken by 4 callers while 8 saves evict.
        let store = SqlChallengeStore::open(pool.clone(), 5).await.unwrap().replace_oldest_when_full();
        let (mut taken, mut evicted, mut double, mut other) = (0, 0, 0, BTreeMap::<String, usize>::new());
        for _ in 0..150 {
            sqlx::query("DELETE FROM rullst_connect_login_challenges").execute(&pool).await.unwrap();
            let victim = store.save(&challenge(100, 290)).await.unwrap();
            for index in 0..4u64 { store.save(&challenge(100, 300 + index)).await.unwrap(); }
            let takes: Vec<_> = (0..4).map(|_| { let (store, victim) = (store.clone(), victim.clone()); tokio::spawn(async move { store.take(&victim, 200).await }) }).collect();
            let saves: Vec<_> = (0..8u64).map(|index| { let store = store.clone(); tokio::spawn(async move { store.save(&challenge(100, 600 + index)).await }) }).collect();
            let mut wins = 0;
            for take in takes { match take.await.unwrap() { Ok(_) => wins += 1, Err(ChallengeError::NotFound) => {}, Err(error) => *other.entry(format!("take {error:?}")).or_default() += 1 } }
            for save in saves { if let Err(error) = save.await.unwrap() { *other.entry(format!("save {error:?}")).or_default() += 1; } }
            match wins { 0 => evicted += 1, 1 => taken += 1, _ => double += 1 }
            assert!(store.take(&victim, 200).await.is_err(), "a taken or replaced challenge is gone");
        }
        println!("PROBE {name} r2: victim taken once={taken} evicted first={evicted} DOUBLE USE={double} other errors={other:?}");
        assert_eq!(double, 0);

        // R4: 16 concurrent saves into a store one below its limit, then 30 one by one.
        let store = SqlChallengeStore::open(pool.clone(), 20).await.unwrap().replace_oldest_when_full();
        let (mut most, mut after) = (0u64, 0u64);
        for _ in 0..20 {
            sqlx::query("DELETE FROM rullst_connect_login_challenges").execute(&pool).await.unwrap();
            for index in 0..19u64 { store.save(&challenge(100, 300 + index)).await.unwrap(); }
            let saves: Vec<_> = (0..16u64).map(|index| { let store = store.clone(); tokio::spawn(async move { store.save(&challenge(100, 600 + index)).await }) }).collect();
            for save in saves { if let Err(error) = save.await.unwrap() { println!("PROBE {name} r4 save error {error:?}"); } }
            most = most.max(store.count().await.unwrap());
            for index in 0..30u64 { store.save(&challenge(100, 640 + index)).await.unwrap(); }
            after = after.max(store.count().await.unwrap());
        }
        println!("PROBE {name} r4: limit 20, most rows after the concurrent saves={most}, after 30 more={after}");

        // R5: 400 saves at once, over the pool of 16.
        sqlx::query("DELETE FROM rullst_connect_login_challenges").execute(&pool).await.unwrap();
        for index in 0..20u64 { store.save(&challenge(100, 300 + index)).await.unwrap(); }
        let (mut failed, started) = (0, std::time::Instant::now());
        for _ in 0..10 {
            let saves: Vec<_> = (0..400u64).map(|index| { let store = store.clone(); tokio::spawn(async move { store.save(&challenge(100, 600 + index % 80)).await }) }).collect();
            for save in saves { if save.await.unwrap().is_err() { failed += 1; } }
        }
        println!("PROBE {name} r5: failed={failed}/4000 rows={} in {:?}", store.count().await.unwrap(), started.elapsed());

        // R3: a refusing handle and a replacing handle on one table; and a smaller limit on one handle.
        sqlx::query("DELETE FROM rullst_connect_login_challenges").execute(&pool).await.unwrap();
        let big = SqlChallengeStore::open(pool.clone(), 50).await.unwrap().replace_oldest_when_full();
        for index in 0..50u64 { big.save(&challenge(100, 300 + index)).await.unwrap(); }
        let small = SqlChallengeStore::open(pool.clone(), 5).await.unwrap().replace_oldest_when_full();
        small.save(&challenge(100, 690)).await.unwrap();
        println!("PROBE {name} r3: table held 50 live challenges; one save through a handle with limit 5 left {}", big.count().await.unwrap());
    }
    } }
    #[cfg(feature = "postgres")]
    race!(race_postgres, sqlx::Postgres);
    #[cfg(feature = "mysql")]
    race!(race_mysql, sqlx::MySql);
}

#[cfg(feature = "postgres")]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "probe"]
async fn probe_postgres_race() {
    let pool = sqlx::postgres::PgPoolOptions::new().max_connections(16).connect(&url("RULLST_CONNECT_TEST_POSTGRES_URL")).await.unwrap();
    sqlx::query("DROP TABLE IF EXISTS rullst_connect_login_challenges").execute(&pool).await.unwrap();
    probe_probe::race_postgres(pool, "postgres").await;
}

#[cfg(feature = "mysql")]
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "probe"]
async fn probe_mysql_race() {
    let pool = sqlx::mysql::MySqlPoolOptions::new().max_connections(16).connect(&url("RULLST_CONNECT_TEST_MYSQL_URL")).await.unwrap();
    sqlx::query("DROP TABLE IF EXISTS rullst_connect_login_challenges").execute(&pool).await.unwrap();
    probe_probe::race_mysql(pool, &std::env::var("PROBE_SERVER").unwrap()).await;
}

PROBE_EOF
python3 - <<'PY'
import re,os
p='rullst-connect/src/challenge/sql/mysql.rs'; s=open(p).read()
s=s.replace('        move |error| {','        move |error| {\n            eprintln!("PROBE-SQL {operation} {:?}", error.as_database_error().map(|e| e.message().to_string()));',1)
if False:
    s=re.sub(r'\.map_err\(\|_\| unavailable\("([^"]*)"\)\)', r'.map_err(|error| { eprintln!("PROBE-SQL {} {:?}", "\1", error.as_database_error().map(|e| (e.code().map(|c| c.into_owned()), e.message().to_string()))); unavailable("\1") })', s)
open(p,'w').write(s)
PY
export PROBE_VARIANT=current
start() { docker run -d -q --name "$1" -e MYSQL_ALLOW_EMPTY_PASSWORD=yes -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=yes -e MYSQL_DATABASE=c -e MARIADB_DATABASE=c -p "127.0.0.1:$2:3306" "$3" "${@:4}" >/dev/null; }
start my8 3308 mysql@sha256:76f0358884cb92d9a086d24e5671c38048d3fef40f2588703d73eb55392d6b69
start ma114 3311 mariadb:11.4@sha256:d1891ede5a559f1086f55053bb8cc1569b0298338c4d72d71725a7f74f6ba620
start ma118 3312 mariadb:11.8
start my8st 3313 mysql@sha256:76f0358884cb92d9a086d24e5671c38048d3fef40f2588703d73eb55392d6b69 --binlog-format=STATEMENT
start ma118st 3314 mariadb:11.8 --log-bin --server-id=1 --binlog-format=STATEMENT
docker run -d -q --name pg -e POSTGRES_HOST_AUTH_METHOD=trust -p 127.0.0.1:5439:5432 postgres@sha256:29342cb52157b098821961d2c14eec3c019071f56a5d559e990cf07cf541ea9b >/dev/null
cargo test --locked -p rullst-connect --no-default-features --features postgres,mysql --test challenge_sql_servers --no-run 2>&1 | tail -3
for s in my8 ma114 ma118 my8st ma118st; do for i in $(seq 90); do docker exec $s sh -c '(mysqladmin ping -h127.0.0.1 -uroot --silent || mariadb-admin ping -h127.0.0.1 -uroot --silent) 2>/dev/null' >/dev/null && break; sleep 1; done; docker exec $s sh -c '(mysql -uroot -h127.0.0.1 -e "select version(), @@tx_isolation" || mysql -uroot -h127.0.0.1 -e "select version(), @@transaction_isolation" || mariadb -uroot -h127.0.0.1 -e "select version(), @@transaction_isolation, @@innodb_snapshot_isolation") 2>/dev/null' || true; done
T="cargo test --locked -p rullst-connect --no-default-features --features postgres,mysql --test challenge_sql_servers -- --ignored --nocapture --exact"
run() { $T "$@" > out.txt 2>&1 || echo "TEST FAILED $PROBE_SERVER"; grep -v PROBE-SQL out.txt | grep -E "PROBE|panicked|assert|left|right" | cut -c1-600; (grep PROBE-SQL out.txt | sort | uniq -c | sort -rn | head -12) || true; }
probe() { echo "=== $PROBE_VARIANT my8"; PROBE_SERVER=my8 RULLST_CONNECT_TEST_MYSQL_URL=mysql://root@127.0.0.1:3308/c run probe_mysql_race
echo "=== $PROBE_VARIANT ma114"; PROBE_SERVER=ma114 RULLST_CONNECT_TEST_MYSQL_URL=mysql://root@127.0.0.1:3311/c run probe_mysql_race
echo "=== $PROBE_VARIANT ma118"; PROBE_SERVER=ma118 RULLST_CONNECT_TEST_MYSQL_URL=mysql://root@127.0.0.1:3312/c run probe_mysql_race
echo "=== $PROBE_VARIANT pg"; RULLST_CONNECT_TEST_POSTGRES_URL=postgres://postgres@127.0.0.1:5439/postgres run probe_postgres_race; }

for s in my8st ma118st; do docker exec $s sh -c '(mysql -uroot -h127.0.0.1 -e "select @@log_bin, @@binlog_format" || mariadb -uroot -h127.0.0.1 -e "select @@log_bin, @@binlog_format") 2>/dev/null'; done
for pair in my8:3308 ma114:3311 ma118:3312 my8st:3313 my8st:3313 my8st:3313 ma118st:3314; do echo "=== $pair"; PROBE_SERVER=${pair%:*} RULLST_CONNECT_TEST_MYSQL_URL=mysql://root@127.0.0.1:${pair#*:}/c run probe_mysql_race; done
for p in 3308 3312 3313; do RULLST_CONNECT_TEST_MYSQL_URL=mysql://root@127.0.0.1:$p/c $T mysql_challenge_contract > o 2>&1 || true; echo "contract $p"; grep -E "test result|panicked" -A2 o; done
cargo test -p rullst-connect --all-features --lib challenge 2>&1 | grep -E "test result|panicked|^error"
git checkout -q rullst-connect; cargo clippy -p rullst-connect --all-features --all-targets -- -D warnings 2>&1 | grep -E "^(error|warning)|-->|Finished"
