use rullst_mail::*; use std::{sync::{Arc, atomic::{AtomicUsize, Ordering::SeqCst}}, time::Duration};
#[derive(Clone, Default)] struct Count(Arc<AtomicUsize>);
#[async_trait::async_trait] impl MailDriver for Count { async fn send(&self, _: &Message) -> Result<(), MailError> { self.0.fetch_add(1, SeqCst); Ok(()) } }
fn msg(bad: bool) -> Message { let mut c = vec![b'a'; 200_000]; if bad { c[199_999] = 0; } Message::new().from("a@example.com").to("b@example.com").subject("s").text("t").attach(Attachment::new("n.txt", c, "text/plain")) }
fn rt(n: usize) -> tokio::runtime::Runtime { tokio::runtime::Builder::new_multi_thread().worker_threads(2).max_blocking_threads(n).enable_all().build().unwrap() }
#[test] fn zz_all() {
    let c = Count::default(); let g = Arc::new(AttachmentInspectionGuard::new(c.clone(), LocalAttachmentInspector::strict()));
    // Pool full for 1 s; sends wait, are cancelled, then one completes.
    let r = rt(1);
    r.block_on(async {
        let hold = tokio::task::spawn_blocking(|| std::thread::sleep(Duration::from_secs(1)));
        tokio::time::sleep(Duration::from_millis(50)).await;
        let mut cancelled = 0; for _ in 0..40 { cancelled += usize::from(tokio::time::timeout(Duration::from_millis(5), g.send(&msg(false))).await.is_err()); }
        println!("A full pool: cancelled {cancelled} delivered {}", c.0.load(SeqCst));
        hold.await.unwrap();
        println!("A after: good {:?} bad {:?} delivered {}", g.send(&msg(false)).await, g.send(&msg(true)).await, c.0.load(SeqCst));
    });
    // The runtime goes away while a scan is queued.
    let r = rt(1); let (g2, c0) = (g.clone(), c.0.load(SeqCst));
    r.spawn_blocking(|| std::thread::sleep(Duration::from_millis(300))); let j = r.spawn(async move { g2.send(&msg(false)).await });
    std::thread::sleep(Duration::from_millis(50)); r.shutdown_background(); std::thread::sleep(Duration::from_millis(500));
    println!("A runtime shut down: finished {} delivered {}", j.is_finished(), c.0.load(SeqCst) - c0);
    println!("A next runtime: {:?}", rt(2).block_on(async { tokio::time::timeout(Duration::from_secs(3), g.send(&msg(false))).await }));
    // block_on from inside the blocking pool, as a synchronous handler does.
    let r = rt(2); let h = r.handle().clone(); let (tx, rx) = std::sync::mpsc::channel();
    let b = Arc::new(std::sync::Barrier::new(2));
    for _ in 0..2 { let (h2, g, tx, b) = (h.clone(), g.clone(), tx.clone(), b.clone()); r.spawn_blocking(move || { b.wait(); let x = h2.block_on(g.send(&msg(false))); let _ = tx.send(x.is_ok()); }); }
    println!("A block_on in a pool of 2, both used: {:?}", rx.recv_timeout(Duration::from_secs(5)));
    r.shutdown_background();
}
