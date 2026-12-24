//! Review probe. PART=kill: what SqlChatMemory answers when KILL QUERY stops a
//! statement. PART=cancel: what cancelled calls leave in its own pool.
use rullst_ai::*;
use rullst_core::security::TenantContext;
use sqlx::{Row, any::AnyPoolOptions};
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, atomic::{AtomicBool, Ordering::SeqCst}};
use std::time::{Duration, Instant};
#[tokio::main]
async fn main() {
    sqlx::any::install_default_drivers();
    let (url, safe) = (std::env::var("URL").unwrap(), std::env::var("SAFE_URL").unwrap());
    let config = ChatMemoryConfig::try_new(20, 100).unwrap();
    let store = SqlChatMemory::connect(url.clone(), config).await.unwrap();
    let checker = SqlChatMemory::connect(safe.clone(), config).await.unwrap();
    checker.prepare_schema().await.unwrap();
    let count = Arc::new(Mutex::new(BTreeMap::<String, u64>::new()));
    let note = |c: &Arc<Mutex<BTreeMap<String, u64>>>, t: String| *c.lock().unwrap().entry(t).or_default() += 1;
    if std::env::var("PART").unwrap() == "cancel" {
        let start = Instant::now(); let mut tasks = tokio::task::JoinSet::new();
        for w in 0..32_u64 { let (store, count) = (store.clone(), count.clone()); tasks.spawn(async move {
            let mut x = (w + 1) * 7919; let tenant = TenantContext::try_new(format!("t{w}")).unwrap(); let mut n = 0;
            while start.elapsed() < Duration::from_secs(15) { n += 1; x ^= x << 13; x ^= x >> 7; x ^= x << 17;
                let talk = ConversationId::try_new(format!("c{}", n % 50)).unwrap();
                let work = async { store.ensure_conversation(&tenant, &talk).await?; let h = store.history(&tenant, &talk).await?; store.append_exchange(&tenant, &talk, h.revision(), "u", "a").await?; if n % 5 == 0 { store.delete_conversation(&tenant, &talk).await?; } Ok::<_, ChatMemoryError>(()) };
                match tokio::time::timeout(Duration::from_micros(x % 12_000), work).await { Err(_) => note(&count, "stopped".into()), Ok(Ok(())) => note(&count, "done".into()), Ok(Err(e)) => note(&count, format!("{e:?}")) }
            }
        }); }
        while tasks.join_next().await.is_some() {}
        tokio::time::sleep(Duration::from_secs(8)).await; let mut held = Vec::new(); let t = Instant::now();
        for _ in 0..5 { if let Ok(Ok(mut c)) = tokio::time::timeout(Duration::from_secs(4), store.pool().acquire()).await { if let Ok(Ok(_)) = tokio::time::timeout(Duration::from_secs(4), sqlx::query("SELECT 1").fetch_one(&mut *c)).await { held.push(c); } } }
        println!("  chat memory, cancelled calls: {:?}; after 8 s idle {} of 5 connections usable ({:?})", count.lock().unwrap(), held.len(), t.elapsed()); std::process::exit(0);
    }
    let stop = Arc::new(AtomicBool::new(false));
    let killer = { let (safe, stop) = (safe.clone(), stop.clone()); tokio::spawn(async move { let admin = AnyPoolOptions::new().max_connections(1).connect(&safe).await.unwrap(); let (mut x, mut kills) = (7_u64, 0_u64);
        while !stop.load(SeqCst) { let ids: Vec<i64> = sqlx::query("SELECT CAST(ID AS SIGNED) AS id FROM information_schema.PROCESSLIST WHERE USER = 'app'").fetch_all(&admin).await.unwrap_or_default().iter().map(|r| r.get("id")).collect(); if ids.is_empty() { continue; } x ^= x << 13; x ^= x >> 7; x ^= x << 17;
            if sqlx::raw_sql(sqlx::AssertSqlSafe(format!("KILL QUERY {}", ids[x as usize % ids.len()]))).execute(&admin).await.is_ok() { kills += 1; } } kills }) };
    let start = Instant::now(); let mut tasks = tokio::task::JoinSet::new();
    for w in 0..8_u64 { let (store, checker, count) = (store.clone(), checker.clone(), count.clone()); tasks.spawn(async move {
        let tenant = TenantContext::try_new(format!("k{w}")).unwrap(); let mut n = 0;
        while start.elapsed() < Duration::from_secs(25) { n += 1; let talk = ConversationId::try_new(format!("c{n}")).unwrap(); // one writer: no real conflict exists
            checker.ensure_conversation(&tenant, &talk).await.unwrap(); let answer = store.append_exchange(&tenant, &talk, 0, "u", "a").await;
            let h = loop { if let Ok(h) = checker.history(&tenant, &talk).await { break h; } };
            note(&count, match answer { Ok(_) => format!("append Ok, revision {}", h.revision()), Err(ChatMemoryError::RevisionConflict) => format!("append RevisionConflict WITHOUT ANOTHER WRITER, revision {}", h.revision()), Err(e) => format!("append {e:?}, revision {}", h.revision()) });
            if h.revision() == 0 { while checker.append_exchange(&tenant, &talk, 0, "u", "a").await.is_err() {} }
            let answer = store.delete_conversation(&tenant, &talk).await;
            let left = |t: &'static str| { let (checker, tenant, talk) = (checker.clone(), tenant.clone(), talk.clone()); async move { let sql = format!("SELECT COUNT(*) AS n FROM rullst_ai_chat_{t} WHERE tenant_id = ? AND conversation_id = ?"); sqlx::query(sqlx::AssertSqlSafe(sql)).bind(tenant.tenant_id.clone()).bind(talk.as_str().to_string()).fetch_one(checker.pool()).await.unwrap().get::<i64, _>("n") } };
            let state = format!("{} conversation {} messages left", left("sessions").await, left("messages").await); note(&count, format!("delete {}: {state}", match answer { Ok(b) => format!("Ok({b})"), Err(e) => format!("{e:?}") }));
            while checker.delete_conversation(&tenant, &talk).await.is_err() {}
        } }); }
    while let Some(d) = tasks.join_next().await { d.unwrap(); } stop.store(true, SeqCst);
    println!("  kills {}", killer.await.unwrap()); for (t, n) in count.lock().unwrap().iter() { println!("  {n:7} {t}"); }
}
