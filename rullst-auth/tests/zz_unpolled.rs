use futures_util::{StreamExt, stream};
use rullst_auth::auth::{hash_password_async, verify_password_async};
use std::time::{Duration, Instant};

// An import: many hashes at a time; `inner` awaits another hash per result.
async fn import(at_a_time: usize, inner: bool) -> usize {
    let mut done = 0;
    let mut hashes = stream::iter(0..60)
        .map(|i| hash_password_async(format!("password-{i}")))
        .buffer_unordered(at_a_time);
    while let Some(hash) = hashes.next().await {
        let hash = hash.unwrap();
        if inner {
            verify_password_async("x", hash).await;
        } else {
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        done += 1;
    }
    done
}

#[tokio::test(flavor = "multi_thread")]
async fn unpolled() {
    let hash = hash_password_async("a login").await.unwrap();
    for (at_a_time, inner) in [(4, false), (32, false), (4, true), (8, true), (32, true)] {
        let begin = Instant::now();
        let task = tokio::spawn(import(at_a_time, inner));
        let mut worst = Duration::ZERO;
        let mut stuck = false;
        while !task.is_finished() && begin.elapsed() < Duration::from_secs(20) {
            let start = Instant::now();
            let login = verify_password_async("a login", hash.clone());
            if tokio::time::timeout(Duration::from_secs(5), login).await.is_err() {
                stuck = true;
            }
            worst = worst.max(start.elapsed());
        }
        println!("RESULT at_a_time={at_a_time} inner={inner} finished={} in {:?} login_worst={worst:?} login_stuck={stuck}", task.is_finished(), begin.elapsed());
        task.abort();
        tokio::time::sleep(Duration::from_millis(300)).await;
    }
}
