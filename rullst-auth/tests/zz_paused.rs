use rullst_auth::*;
use std::time::Duration;
use tokio::time::{self, timeout};
#[tokio::test(start_paused = true)]
async fn paused() {
    let h = hash_password("x").unwrap();
    let l = Duration::from_secs(30);
    println!("PAUSED auth timeout only: {:?}", timeout(l, verify_password_async("x", h.clone())).await);
    time::resume();
    println!("PAUSED auth after resume: {:?}", timeout(l, verify_password_async("x", h.clone())).await);
    time::pause();
    let s = time::Instant::now(); time::sleep(l).await;
    println!("PAUSED auth paused again, slept {:?}; sync {}", s.elapsed(), verify_password("x", &h));
}
