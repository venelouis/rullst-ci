//! The bound on concurrent password work.

use super::*;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Barrier};
use std::time::Duration;

/// The tests that take every place, one at a time: two would each wait for
/// the places the other has.
static TURN: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// Every place of [`PASSWORD_WORK`], until the senders are dropped.
async fn hold_all_places() -> Vec<std::sync::mpsc::Sender<()>> {
    let mut release = Vec::new();
    for _ in 0..password_work_limit() {
        let (sender, released) = channel::<()>();
        let (started, has_started) = tokio::sync::oneshot::channel();
        tokio::spawn(bounded(move || {
            let _ = started.send(());
            let _ = released.recv();
        }));
        has_started.await.unwrap();
        release.push(sender);
    }
    release
}

#[tokio::test]
async fn as_much_work_runs_at_once_as_the_limit_says_and_all_of_it_finishes() {
    let _turn = TURN.lock().await;
    let limit = password_work_limit();
    let cpus = std::thread::available_parallelism().map_or(4, std::num::NonZeroUsize::get);
    assert_eq!(limit, cpus.clamp(4, 1024));
    let running = Arc::new(AtomicUsize::new(0));
    let most = Arc::new(AtomicUsize::new(0));
    // Passed only when `limit` of them run together.
    let together = Arc::new(Barrier::new(limit));
    let calls: Vec<_> = (0..3 * limit)
        .map(|index| {
            let (running, most, together) = (running.clone(), most.clone(), together.clone());
            tokio::spawn(bounded(move || {
                most.fetch_max(running.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                together.wait();
                running.fetch_sub(1, Ordering::SeqCst);
                index
            }))
        })
        .collect();
    for (index, call) in calls.into_iter().enumerate() {
        let done = tokio::time::timeout(Duration::from_secs(60), call).await;
        assert_eq!(done.unwrap().unwrap(), Some(index));
    }
    assert_eq!(most.load(Ordering::SeqCst), limit);
}

#[tokio::test]
async fn work_runs_in_arrival_order_and_leaves_with_its_caller() {
    let _turn = TURN.lock().await;
    let held = hold_all_places().await;
    let (ran, order) = channel();
    let mut calls: Vec<_> = (0..6)
        .map(|index| {
            let ran = ran.clone();
            Box::pin(bounded(move || ran.send(index).unwrap()))
        })
        .collect();
    for call in &mut calls {
        assert!(futures_util::poll!(call).is_pending());
    }
    drop((calls.remove(2), ran));
    // One place is free: the work that waits runs one after the other.
    let mut held = held.into_iter();
    drop(held.next());
    for call in calls {
        let done = tokio::time::timeout(Duration::from_secs(60), call).await;
        assert_eq!(done.unwrap(), Some(()));
    }
    assert_eq!(order.iter().collect::<Vec<_>>(), [0, 1, 3, 4, 5]);
}

/// A program that holds calls it does not poll, as `buffer_unordered` and
/// `select!` do, while it awaits one more.
#[tokio::test]
async fn calls_that_are_not_polled_hold_up_nobody() {
    let mut held: Vec<_> = (0..3 * password_work_limit())
        .map(|_| Box::pin(hash_password_async("correct horse")))
        .collect();
    for call in &mut held {
        let _ = futures_util::poll!(call);
    }
    let next = tokio::time::timeout(
        Duration::from_secs(60),
        verify_password_async("correct horse", DUMMY_PASSWORD_HASH),
    );
    assert_eq!(next.await, Ok(false));
}

#[tokio::test]
async fn work_that_panics_has_no_result() {
    assert_eq!(bounded(|| -> u8 { panic!("fixture") }).await, None);
    assert_eq!(bounded(|| 7).await, Some(7));
}

/// Both public functions wait for the process-wide places.
#[tokio::test]
async fn hashing_and_verifying_share_the_process_limit() {
    let _turn = TURN.lock().await;
    let hash = hash_password("correct horse").unwrap();
    let held = hold_all_places().await;
    let wait = Duration::from_millis(300);
    let hashing = tokio::time::timeout(wait, hash_password_async("correct horse"));
    let verifying = tokio::time::timeout(wait, verify_password_async("correct horse", &hash));
    let (hashing, verifying) = tokio::join!(hashing, verifying);
    assert!(hashing.is_err() && verifying.is_err());
    drop(held);
    assert!(verify_password_async("correct horse", hash).await);
    assert!(hash_password_async("correct horse").await.is_ok());
}
