#![allow(warnings)]
//! Review harness: the queue under load, with threads that cannot start.
use rullst_core::work_queue::WorkQueue;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::SeqCst};
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

struct Rng(u64);
impl Rng { fn n(&mut self, m: usize) -> usize { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 >> 11) as usize % m } }
fn queue(places: usize) -> &'static WorkQueue { Box::leak(Box::new(WorkQueue::new("zz-q", places))) }
fn spin(d: Duration) { let s = Instant::now(); while s.elapsed() < d { std::hint::spin_loop() } }
fn threads() -> usize { std::fs::read_dir("/proc/self/task").map_or(0, |d| d.count()) }
fn poll_once<F: Future + ?Sized>(f: &mut Pin<Box<F>>) -> bool { f.as_mut().poll(&mut Context::from_waker(Waker::noop())).is_ready() }
fn limit_threads(on: bool) { let mut l = libc::rlimit { rlim_cur: 0, rlim_max: 0 }; unsafe { libc::getrlimit(libc::RLIMIT_NPROC, &mut l); l.rlim_cur = if on { 1 } else { l.rlim_max }; assert_eq!(libc::setrlimit(libc::RLIMIT_NPROC, &l), 0); } }
static ELSEWHERE: AtomicU64 = AtomicU64::new(0);

async fn must<T>(what: &str, f: impl Future<Output = T>) -> T {
    match tokio::time::timeout(Duration::from_secs(30), f).await { Ok(t) => t, Err(_) => { println!("LOST: {what} got no answer in 30 s"); std::process::exit(9) } }
}
fn job(q: &'static WorkQueue, weight: usize, us: usize, live: &Arc<()>, running: &Arc<AtomicUsize>, places: usize, i: usize, panics: bool) -> Pin<Box<dyn Future<Output = Option<usize>> + Send>> {
    let (live, running) = (live.clone(), running.clone());
    Box::pin(q.run(weight, move |_| {
        let _live = live;
        if running.fetch_add(1, SeqCst) >= places { println!("LIMIT: more than {places} run"); std::process::exit(8) }
        if std::thread::current().name() != Some("zz-q") { ELSEWHERE.fetch_add(1, SeqCst); }
        spin(Duration::from_micros(us as u64));
        running.fetch_sub(1, SeqCst);
        if panics { std::panic::resume_unwind(Box::new("fixture")) }
        i
    }))
}
/// Calls of every kind; every awaited one must get its own answer.
async fn stress(places: usize, secs: u64, flip: bool) {
    let q = queue(places);
    let before = threads();
    let (live, running, stop, ops) = (Arc::new(()), Arc::new(AtomicUsize::new(0)), Arc::new(AtomicBool::new(false)), Arc::new(AtomicU64::new(0)));
    let flipper = flip.then(|| { let stop = stop.clone(); std::thread::spawn(move || { let mut r = Rng(99); while !stop.load(SeqCst) { limit_threads(r.n(2) == 0); std::thread::sleep(Duration::from_micros(200 + r.n(4000) as u64)); } limit_threads(false); }) });
    let hs: Vec<_> = (0..48u64).map(|t| { let (live, running, stop, ops) = (live.clone(), running.clone(), stop.clone(), ops.clone()); tokio::spawn(async move {
        let mut r = Rng(0x9E37_79B9 + t * 7919);
        let mut i = 0;
        while !stop.load(SeqCst) {
            i += 1;
            let (w, us) = (if r.n(2) == 0 { 0 } else { r.n(100_000) }, [0, 0, 1, 20, 200][r.n(5)]);
            macro_rules! j { ($p:expr) => { job(q, w, us, &live, &running, places, i, $p) } }
            match r.n(9) {
                0 => { let mut f = j!(false); poll_once(&mut f); }
                1 => { let _ = tokio::time::timeout(Duration::from_micros(r.n(300) as u64), j!(false)).await; }
                2 => assert_eq!(must("a call that panics", j!(true)).await, None),
                3 => { let mut held: Vec<_> = (0..6).map(|_| j!(false)).collect(); let ready: Vec<bool> = held.iter_mut().map(poll_once).collect(); assert_eq!(must("a call next to held ones", j!(false)).await, Some(i)); for (f, ready) in held.into_iter().zip(ready) { if !ready { assert_eq!(must("a held call", f).await, Some(i)); } } }
                4 => for _ in 0..30 { assert_eq!(must("one after the other", job(q, 0, 0, &live, &running, places, i, false)).await, Some(i)); },
                _ => assert_eq!(must("a call", j!(false)).await, Some(i)),
            }
            ops.fetch_add(1, SeqCst);
            if r.n(20) == 0 { tokio::time::sleep(Duration::from_micros(r.n(500) as u64)).await }
        }
    }) }).collect();
    tokio::time::sleep(Duration::from_secs(secs)).await;
    stop.store(true, SeqCst);
    for h in hs { h.await.unwrap(); }
    if let Some(f) = flipper { tokio::task::block_in_place(|| f.join().unwrap()); }
    let s = Instant::now();
    while threads() > before && s.elapsed() < Duration::from_secs(5) { tokio::time::sleep(Duration::from_millis(5)).await }
    println!("stress places {places}{}: {} steps, no call lost; run in place {}; closures left {}; threads before {before} after {}", if flip { ", threads refused half of the time" } else { "" }, ops.load(SeqCst), ELSEWHERE.swap(0, SeqCst), Arc::strong_count(&live) - 1, threads());
}
/// One caller, one call after the other: each meets a thread that leaves.
async fn edge(places: usize, n: usize) {
    let q = queue(places); let mut r = Rng(5); let s = Instant::now();
    for i in 0..n { assert_eq!(must("the next call", q.run(0, move |_| i)).await, Some(i)); let p = r.n(400); for _ in 0..p { std::hint::spin_loop() } }
    println!("edge places {places}: {n} calls, {:.1?} each", s.elapsed() / n as u32);
}
struct MaxPoll<F>(Pin<Box<F>>, Duration);
impl<F: Future> Future for MaxPoll<F> { type Output = (F::Output, Duration); fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> { let s = Instant::now(); let r = self.0.as_mut().poll(cx); self.1 = self.1.max(s.elapsed()); r.map(|r| (r, self.1)) } }
fn med(mut v: Vec<Duration>) -> String { v.sort(); let n = v.len(); format!("p50 {:8.2?} p99 {:8.2?} max {:8.2?}", v[n / 2], v[n * 99 / 100], v[n - 1]) }
/// No thread starts; 5 ms of work arrives at `load` times what the places can do.
async fn held(places: usize, load: f64, secs: u64) {
    let q = queue(places);
    let gap = Duration::from_secs_f64(0.005 / places as f64 / load);
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let rt = tokio::runtime::Handle::current();
    let n = (secs as f64 / gap.as_secs_f64()) as usize;
    let on = Arc::new(AtomicBool::new(false)); let on2 = on.clone();
    std::thread::spawn(move || { while !on2.load(SeqCst) { std::thread::sleep(Duration::from_millis(1)) } let s0 = Instant::now(); for i in 0..n { let due = s0 + gap * i as u32; if let Some(d) = due.checked_duration_since(Instant::now()) { std::thread::sleep(d) } let tx = tx.clone(); let s = Instant::now(); rt.spawn(async move { let (r, hold) = MaxPoll(Box::pin(q.run(0, |_| spin(Duration::from_millis(5)))), Duration::ZERO).await; assert!(r.is_some()); let _ = tx.send((s.elapsed(), hold)); }); } });
    let (ttx, mut trx) = tokio::sync::mpsc::unbounded_channel(); let stop = Arc::new(AtomicBool::new(false)); let st = stop.clone(); let rt = tokio::runtime::Handle::current();
    std::thread::spawn(move || while !st.load(SeqCst) { let (t, s) = (ttx.clone(), Instant::now()); rt.spawn(async move { let _ = t.send(s.elapsed()); }); std::thread::sleep(Duration::from_millis(5)) });
    limit_threads(true); on.store(true, SeqCst);
    let (mut lat, mut hold) = (vec![], vec![]);
    while let Some((l, h)) = rx.recv().await { lat.push(l); hold.push(h) }
    stop.store(true, SeqCst); let mut tiny = vec![]; while let Some(t) = trx.recv().await { tiny.push(t) }
    limit_threads(false);
    println!("held places {places} load {load}: {n} calls of 5 ms in {secs} s, no thread starts: call {} | holds its worker {} | a tiny task next to it {}", med(lat), med(hold), med(tiny));
}
struct Bomb; impl Drop for Bomb { fn drop(&mut self) { panic!("the payload panics when it is freed") } }
async fn bomb() {
    let q = queue(1);
    let first = q.run(0, |_| -> u8 { std::panic::panic_any(Bomb) }).await;
    let second = tokio::time::timeout(Duration::from_secs(3), q.run(0, |_| 1u8)).await;
    println!("payload whose drop panics: first {first:?}, the next call {second:?}");
}
/// Runtimes that end while their calls wait and run.
fn runtimes() {
    let q = queue(2);
    for round in 0..300 {
        let rt = if round % 2 == 0 { tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build().unwrap() } else { tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap() };
        for _ in 0..12 { rt.spawn(q.run(0, |_| spin(Duration::from_micros(300)))); }
        rt.block_on(async { tokio::time::sleep(Duration::from_micros(200)).await });
        match round % 3 { 0 => rt.shutdown_background(), 1 => rt.shutdown_timeout(Duration::from_micros(50)), _ => drop(rt) }
    }
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
    assert_eq!(rt.block_on(async { must("a call after 300 ended runtimes", q.run(0, |_| 7)).await }), Some(7));
    // No runtime at all.
    assert_eq!(futures_util::FutureExt::now_or_never(async { 1 }), Some(1));
    println!("runtimes: 300 ended while calls waited, the queue answers");
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    let f = |i: usize, d: f64| a.get(i).and_then(|x| x.parse().ok()).unwrap_or(d);
    std::panic::set_hook(Box::new(|_| {}));
    if a[1] == "runtimes" { return runtimes(); }
    let w = std::env::var("WORKERS").ok().and_then(|x| x.parse().ok()).unwrap_or(4);
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(w).enable_all().build().unwrap();
    let (cmd, x, y, z) = (a[1].clone(), f(2, 4.0), f(3, 20.0), f(4, 0.0));
    let r = rt.block_on(rt.spawn(async move { match cmd.as_str() {
        "stress" => stress(x as usize, y as u64, z > 0.0).await,
        "edge" => edge(x as usize, y as usize).await,
        "held" => held(x as usize, y, z as u64).await,
        "bomb" => bomb().await,
        _ => panic!(),
    } }));
    if let Err(e) = r { println!("FAILED: {:?}", e.into_panic().downcast_ref::<String>()); std::process::exit(7) }
}
