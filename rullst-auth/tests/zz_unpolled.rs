use futures_util::{StreamExt, future::join_all, stream};
use rullst_auth::auth::{hash_password_async, verify_password_async};
use std::sync::{Arc, atomic::{AtomicUsize, Ordering::SeqCst}};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug, PartialEq)]
enum Body { Save, HashAgain, JoinAll, Handlers }

async fn work(at_a_time: usize, body: Body, done: Arc<AtomicUsize>) {
    if body == Body::JoinAll {
        for _ in 0..200 / at_a_time {
            let n = join_all((0..at_a_time).map(|i| hash_password_async(format!("p{i}")))).await.len();
            done.fetch_add(n, SeqCst);
        }
        return;
    }
    if body == Body::Handlers {
        // Request handlers: one task each, a third of them dropped early.
        let tasks = (0..200).map(|i| { let done = done.clone(); tokio::spawn(async move {
            let limit = Duration::from_millis(if i % 3 == 0 { 20 } else { 60_000 });
            let _ = tokio::time::timeout(limit, hash_password_async("p")).await;
            done.fetch_add(1, SeqCst);
        })});
        join_all(tasks).await;
        return;
    }
    let mut hashes = stream::iter(0..200).map(|i| hash_password_async(format!("p{i}"))).buffer_unordered(at_a_time);
    while let Some(hash) = hashes.next().await {
        let hash = hash.unwrap();
        if body == Body::HashAgain { verify_password_async("x", hash).await; }
        else { tokio::time::sleep(Duration::from_millis(20)).await; }
        done.fetch_add(1, SeqCst);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn unpolled() {
    let hash = hash_password_async("a login").await.unwrap();
    let begin = Instant::now(); verify_password_async("a login", hash.clone()).await;
    let cpus = std::thread::available_parallelism().unwrap().get();
    println!("RESULT cpus={cpus} one verification {:?}", begin.elapsed());
    let limit = cpus.max(4);
    for (n, body) in [(limit * 4, Body::Handlers), (limit * 4, Body::JoinAll), (limit * 4, Body::Save), (limit, Body::HashAgain), (limit * 2, Body::HashAgain), (limit * 8, Body::HashAgain)] {
        let done = Arc::new(AtomicUsize::new(0));
        let begin = Instant::now();
        let task = tokio::spawn(work(n, body, done.clone()));
        let (mut worst, mut stuck) = (Duration::ZERO, 0);
        while !task.is_finished() && begin.elapsed() < Duration::from_secs(20) {
            let start = Instant::now();
            if tokio::time::timeout(Duration::from_secs(6), verify_password_async("a login", hash.clone())).await.is_err() { stuck += 1; }
            worst = worst.max(start.elapsed());
        }
        let finished = task.is_finished();
        println!("RESULT {body:?} at_a_time={n} finished={finished} done={}/200 {:?} login_worst={worst:?} logins_stuck={stuck}", done.load(SeqCst), begin.elapsed());
        task.abort(); let _ = task.await;
        let start = Instant::now();
        let ok = tokio::time::timeout(Duration::from_secs(6), verify_password_async("a login", hash.clone())).await.is_ok();
        println!("RESULT   after the program ended: login works={ok} {:?}", start.elapsed());
    }
}
