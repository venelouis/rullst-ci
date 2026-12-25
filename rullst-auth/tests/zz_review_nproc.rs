//! Throwaway review check; not for merging. Linux only: the process is
//! refused every new thread, then signs in.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
#![cfg(target_os = "linux")]

use rullst_auth::{hash_password, hash_password_async, verify_password_async};

const PW: &str = "correct horse battery staple";

#[test]
fn a_refused_thread_still_gives_the_right_answer() {
    let hash = hash_password(PW).unwrap();
    let workers = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let alone = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    // Warm both workers, so that they exist before the limit.
    workers.block_on(async {
        let a = tokio::spawn(async { std::thread::sleep(std::time::Duration::from_millis(50)) });
        let b = tokio::spawn(async { std::thread::sleep(std::time::Duration::from_millis(50)) });
        let _ = (a.await, b.await);
    });
    let pid = std::process::id().to_string();
    let limited = std::process::Command::new("prlimit")
        .args(["--pid", &pid, "--nproc=1:"])
        .status()
        .unwrap();
    assert!(limited.success());
    let refused = std::thread::Builder::new().spawn(|| ()).is_err();
    println!("REVIEW refused: new threads are refused: {refused}");
    assert!(refused, "the limit did not refuse a thread; nothing was tested");

    let (right, wrong, hashed) = alone.block_on(async {
        (
            verify_password_async(PW, hash.clone()).await,
            verify_password_async("wrong", hash.clone()).await,
            hash_password_async(PW).await,
        )
    });
    println!(
        "REVIEW refused, current-thread: right={right} wrong={wrong} hashed={}",
        hashed.is_ok()
    );
    let at = std::time::Instant::now();
    let verdicts = workers.block_on(async {
        let calls: Vec<_> = (0..16)
            .map(|index| {
                let password = if index % 2 == 0 { PW } else { "wrong" };
                tokio::spawn(verify_password_async(password, hash.clone()))
            })
            .collect();
        let mut verdicts = Vec::new();
        for call in calls {
            verdicts.push(call.await.unwrap());
        }
        verdicts
    });
    println!("REVIEW refused, two workers, 16 calls in {:?}: {verdicts:?}", at.elapsed());
    assert!(right && !wrong && hashed.is_ok());
    assert!(verdicts.iter().enumerate().all(|(index, ok)| *ok == (index % 2 == 0)));
}
