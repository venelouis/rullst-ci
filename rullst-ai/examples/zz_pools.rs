//! Review probe: many new pools of SqlChatMemory::connect, each used by callers
//! that stop waiting; how many connections does each pool have afterwards?
use rullst_ai::*;
use rullst_core::security::TenantContext;
use std::sync::{Arc, atomic::{AtomicU64, Ordering::SeqCst}};
use std::time::{Duration, Instant};
#[tokio::main]
async fn main() {
    let url = std::env::var("URL").unwrap(); let max: u64 = std::env::var("MAX_US").unwrap().parse().unwrap();
    let config = ChatMemoryConfig::try_new(20, 100).unwrap();
    SqlChatMemory::connect(url.clone(), config).await.unwrap().prepare_schema().await.unwrap();
    let (done, stopped, failed) = (Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(0)), Arc::new(AtomicU64::new(0)));
    let (mut full, mut dead, mut lost, mut wrong) = (0, 0, 0, 0); let mut late = 0;
    for batch in 0..12_u64 {
        let mut rounds = tokio::task::JoinSet::new();
        for p in 0..8_u64 { let (url, done, stopped, failed) = (url.clone(), done.clone(), stopped.clone(), failed.clone()); rounds.spawn(async move {
            let store = SqlChatMemory::connect(url, config).await.unwrap(); let start = Instant::now(); let mut tasks = tokio::task::JoinSet::new();
            for w in 0..12_u64 { let (store, done, stopped, failed) = (store.clone(), done.clone(), stopped.clone(), failed.clone()); tasks.spawn(async move {
                let mut x = (batch * 1000 + p * 100 + w + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15); let tenant = TenantContext::try_new(format!("t{batch}-{p}-{w}")).unwrap(); let mut n = 0;
                while start.elapsed() < Duration::from_millis(2500) { n += 1; x ^= x << 13; x ^= x >> 7; x ^= x << 17;
                    let talk = ConversationId::try_new(format!("c{}", n % 20)).unwrap();
                    let work = async { store.ensure_conversation(&tenant, &talk).await?; let h = store.history(&tenant, &talk).await?; store.append_exchange(&tenant, &talk, h.revision(), "u", "a").await.map(drop) };
                    match tokio::time::timeout(Duration::from_micros(x % max), work).await { Err(_) => &stopped, Ok(Ok(())) => &done, Ok(Err(_)) => &failed }.fetch_add(1, SeqCst);
                } }); }
            while tasks.join_next().await.is_some() {}
            // At once, then after the hook's limit of 5 s and some margin.
            let probe = |wait: u64| { let store = store.clone(); async move { tokio::time::sleep(Duration::from_secs(wait)).await; let mut held = Vec::new(); let mut wrong = 0_u64;
                for n in 0..5_i64 { if let Ok(Ok(mut c)) = tokio::time::timeout(Duration::from_secs(2), store.pool().acquire()).await { if let Ok(Ok(got)) = tokio::time::timeout(Duration::from_secs(2), sqlx::query_scalar::<_, i64>("SELECT CAST(? AS SIGNED)").bind(n).fetch_one(&mut *c)).await { if got != n { wrong += 1; } held.push(c); } } } (held.len(), wrong) } };
            let now = probe(0).await; let later = probe(7).await; (now, later) }); }
        while let Some(r) = rounds.join_next().await { let ((now, w1), (later, w2)) = r.unwrap(); late += 5 - now; wrong += w1 + w2; lost += 5 - later; if later == 5 { full += 1 } if later == 0 { dead += 1 } }
    }
    println!("  limit up to {max} us: done {}, stopped {}, failed {}; of 96 pools {full} have all 5 connections after 7 s, {dead} have none; connections missing at once {late}, after 7 s {lost} of 480; wrong answers {wrong}", done.load(SeqCst), stopped.load(SeqCst), failed.load(SeqCst)); std::process::exit(0);
}
