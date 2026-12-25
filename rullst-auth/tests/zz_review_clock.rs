//! Throwaway review measurements; not for merging.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use rullst_auth::{hash_password, hash_password_async, verify_password_async};
use std::future::Future;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::task::{Context, Poll};
use std::time::Duration;

const PW: &str = "correct horse battery staple";

#[tokio::test(start_paused = true)]
async fn paused_clock_with_a_background_interval() {
    let ticks = Arc::new(AtomicU64::new(0));
    let counted = ticks.clone();
    tokio::spawn(async move {
        let mut every_minute = tokio::time::interval(Duration::from_secs(60));
        loop {
            every_minute.tick().await;
            counted.fetch_add(1, Ordering::SeqCst);
        }
    });
    tokio::task::yield_now().await;
    let before = ticks.load(Ordering::SeqCst);
    let start = tokio::time::Instant::now();
    let real = std::time::Instant::now();
    let hash = hash_password_async(PW).await.unwrap();
    let ok = verify_password_async(PW, hash).await;
    println!(
        "REVIEW interval: ok={ok} virtual={:?} real={:?} ticks={}",
        start.elapsed(),
        real.elapsed(),
        ticks.load(Ordering::SeqCst) - before
    );
}

#[tokio::test(start_paused = true)]
async fn paused_clock_with_a_sleeping_task() {
    let expired = Arc::new(AtomicBool::new(false));
    let flag = expired.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(30 * 60)).await;
        flag.store(true, Ordering::SeqCst);
    });
    tokio::task::yield_now().await;
    let start = tokio::time::Instant::now();
    let hash = hash_password_async(PW).await.unwrap();
    println!(
        "REVIEW sleeper: hashed={} thirty_minute_timer_fired_during_one_hash={} virtual={:?}",
        !hash.is_empty(),
        expired.load(Ordering::SeqCst),
        start.elapsed()
    );
}

#[tokio::test(start_paused = true)]
async fn paused_clock_timeout_and_the_documented_remedy() {
    let hash = hash_password(PW).unwrap();
    let hour = Duration::from_secs(3600);
    let within = tokio::time::timeout(hour, verify_password_async(PW, hash.clone())).await;
    println!("REVIEW timeout around the call, paused: {within:?}");
    tokio::time::resume();
    let again = tokio::time::timeout(hour, verify_password_async(PW, hash)).await;
    tokio::time::pause();
    println!("REVIEW timeout around the call, resumed: {again:?}");
}

fn block_on<F: Future>(future: F) -> F::Output {
    struct Park(std::thread::Thread);
    impl std::task::Wake for Park {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }
    let waker = Arc::new(Park(std::thread::current())).into();
    let mut context = Context::from_waker(&waker);
    let mut future = std::pin::pin!(future);
    loop {
        if let Poll::Ready(value) = future.as_mut().poll(&mut context) {
            return value;
        }
        std::thread::park();
    }
}

#[test]
fn without_a_tokio_runtime() {
    let outcome = std::panic::catch_unwind(|| {
        let hash = block_on(hash_password_async(PW)).unwrap();
        (
            block_on(verify_password_async(PW, hash.clone())),
            block_on(verify_password_async("wrong", hash)),
        )
    });
    println!("REVIEW no runtime (right, wrong): {:?}", outcome.ok());
}

#[test]
fn a_runtime_dropped_with_calls_waiting() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let finished = Arc::new(AtomicUsize::new(0));
    for _ in 0..200 {
        let finished = finished.clone();
        runtime.spawn(async move {
            let _ = hash_password_async(PW).await;
            finished.fetch_add(1, Ordering::SeqCst);
        });
    }
    std::thread::sleep(Duration::from_millis(100));
    let at = std::time::Instant::now();
    drop(runtime);
    println!(
        "REVIEW shutdown: drop took {:?}, {} of 200 finished",
        at.elapsed(),
        finished.load(Ordering::SeqCst)
    );
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let at = std::time::Instant::now();
    let hash = hash_password(PW).unwrap();
    let one = at.elapsed();
    let at = std::time::Instant::now();
    let ok = runtime.block_on(verify_password_async(PW, hash));
    println!(
        "REVIEW after shutdown: ok={ok}, answered in {:?} (one synchronous hash: {one:?})",
        at.elapsed()
    );
}

/// Every caller gets the verdict of its own password and hash, also among
/// callers that leave.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn each_caller_gets_its_own_verdict() {
    let users: Vec<(String, String)> = (0..6)
        .map(|user| {
            let password = format!("password of user {user}");
            let hash = hash_password(&password).unwrap();
            (password, hash)
        })
        .collect();
    let mut calls = Vec::new();
    let mut left = Vec::new();
    for round in 0..4 {
        for (user, (password, hash)) in users.iter().enumerate() {
            let other = &users[(user + 1 + round) % users.len()].0;
            let (password, other, hash) = (password.clone(), other.clone(), hash.clone());
            let right = tokio::spawn(verify_password_async(password.clone(), hash.clone()));
            let wrong = tokio::spawn(verify_password_async(other.clone(), hash.clone()));
            calls.push((true, right));
            calls.push((other == password, wrong));
            let leaves = tokio::spawn(verify_password_async(other, hash));
            left.push(leaves);
        }
    }
    tokio::task::yield_now().await;
    for call in &left {
        call.abort();
    }
    let mut mismatches = 0;
    let total = calls.len();
    for (expected, call) in calls {
        if call.await.unwrap() != expected {
            mismatches += 1;
        }
    }
    println!("REVIEW verdicts: {total} calls, {mismatches} mismatches");
    assert_eq!(mismatches, 0);
}
