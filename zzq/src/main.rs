#![allow(warnings)]
#[cfg(feature = "loom")] pub use loom as rt;
#[cfg(feature = "shuttle")] pub use shuttle as rt;
mod shim;
mod work_queue;
#[path = "broken.rs"] mod broken;
use rt::{future::block_on, thread};
use std::{future::Future, pin::Pin, sync::Arc, sync::atomic::{AtomicUsize as StdAtomic, Ordering::SeqCst}, task::{Context, Waker}};

macro_rules! suite { ($name:ident, $queue:path) => { mod $name { use super::*;
    type Q = $queue;
    pub fn queue(places: usize) -> &'static Q { Box::leak(Box::new(Q::new("q", places))) }
    /// Work that notices when more than `places` run.
    pub fn job(q: &'static Q, places: usize, running: &Arc<StdAtomic>, live: &Arc<()>, i: usize, how: u8) -> Pin<Box<dyn Future<Output = Option<usize>> + Send>> {
        let (running, live) = (running.clone(), live.clone());
        Box::pin(q.run(i * 100, move |waits| {
            let _live = live;
            assert!(running.fetch_add(1, SeqCst) < places, "more than {places} run");
            let _ = waits(); // a step of the model while the work runs
            running.fetch_sub(1, SeqCst);
            if how == 1 { std::panic::resume_unwind(Box::new("fixture")); }
            i
        }))
    }
    pub fn poll_once<F: Future + ?Sized>(f: &mut Pin<Box<F>>) -> bool { f.as_mut().poll(&mut Context::from_waker(Waker::noop())).is_ready() }
    pub fn end(q: &'static Q, live: Arc<()>) { shim::join_all(); assert_eq!(q.peek(), (0, 0), "waiting, threads"); assert_eq!(Arc::strong_count(&live), 1, "work left behind"); }

    /// Two callers; the second one awaits, is dropped after one poll, or its work panics.
    pub fn two(places: usize, fail: u32, step: u64, second: u8) {
        shim::start(fail, step);
        let (q, run, live) = (queue(places), Arc::new(StdAtomic::new(0)), Arc::new(()));
        let (r, l) = (run.clone(), live.clone());
        let b = thread::spawn(move || match second {
            0 => assert_eq!(block_on(job(q, places, &r, &l, 2, 0)), Some(2)),
            1 => { let mut f = job(q, places, &r, &l, 2, 0); let _ = poll_once(&mut f); }
            _ => assert_eq!(block_on(job(q, places, &r, &l, 2, 1)), None),
        });
        assert_eq!(block_on(job(q, places, &run, &live, 1, 0)), Some(1));
        b.join().unwrap();
        end(q, live);
    }
    /// One program that holds two calls it polled once and awaits a third.
    pub fn unpolled(places: usize, fail: u32) {
        shim::start(fail, 1);
        let (q, run, live) = (queue(places), Arc::new(StdAtomic::new(0)), Arc::new(()));
        let mut a = job(q, places, &run, &live, 1, 0); let mut b = job(q, places, &run, &live, 2, 0);
        let (ra, rb) = (poll_once(&mut a), poll_once(&mut b));
        assert_eq!(block_on(job(q, places, &run, &live, 0, 0)), Some(0));
        if !ra { assert_eq!(block_on(a), Some(1)); } else { drop(a) }
        drop(b);
        end(q, live);
    }
    /// Three calls by two callers, one after the other: a call can meet a thread that is about to leave.
    pub fn three(places: usize, fail: u32) {
        shim::start(fail, 1);
        let (q, run, live) = (queue(places), Arc::new(StdAtomic::new(0)), Arc::new(()));
        let (r, l) = (run.clone(), live.clone());
        let b = thread::spawn(move || assert_eq!(block_on(job(q, places, &r, &l, 2, 0)), Some(2)));
        for i in [0, 1] { assert_eq!(block_on(job(q, places, &run, &live, i, 0)), Some(i)); }
        b.join().unwrap();
        end(q, live);
    }
    /// Many callers, each with a few calls of every kind.
    #[cfg(feature = "shuttle")]
    pub fn many() {
        use shuttle::rand::{Rng, thread_rng};
        let mut g = thread_rng();
        shim::start(if g.gen_bool(0.5) { 0 } else { g.r#gen::<u32>() & g.r#gen::<u32>() }, g.gen_range(0..3));
        let places = g.gen_range(1..4);
        let (q, run, live) = (queue(places), Arc::new(StdAtomic::new(0)), Arc::new(()));
        let hs: Vec<_> = (0..g.gen_range(2..6)).map(|_| { let (run, live) = (run.clone(), live.clone()); thread::spawn(move || {
            let mut g = thread_rng();
            let mut held = vec![];
            for _ in 0..g.gen_range(1..4) {
                let i = g.gen_range(0..200);
                match g.gen_range(0..6) {
                    0 => { let mut f = job(q, places, &run, &live, i, 0); let _ = poll_once(&mut f); }
                    1 => assert_eq!(block_on(job(q, places, &run, &live, i, 1)), None),
                    2 => { let mut f = job(q, places, &run, &live, i, 0); if !poll_once(&mut f) { held.push((i, f)); } }
                    _ => assert_eq!(block_on(job(q, places, &run, &live, i, 0)), Some(i)),
                }
            }
            if g.gen_bool(0.5) { for (i, f) in held { assert_eq!(block_on(f), Some(i)); } }
        }) }).collect();
        for h in hs { h.join().unwrap(); }
        end(q, live);
    }
} } }
suite!(real, work_queue::WorkQueue);
suite!(broken_copy, broken::WorkQueue);

#[cfg(feature = "loom")]
fn check(name: String, bound: Option<usize>, f: impl Fn() + Send + Sync + 'static) {
    let n = Arc::new(StdAtomic::new(0)); let n2 = n.clone();
    let s = std::time::Instant::now();
    let mut b = loom::model::Builder::new(); b.preemption_bound = bound; b.max_branches = 100_000; b.max_duration = Some(std::time::Duration::from_secs(600));
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| b.check(move || { n2.fetch_add(1, SeqCst); f() })));
    let why = r.err().map(|e| e.downcast_ref::<String>().cloned().or(e.downcast_ref::<&str>().map(|s| s.to_string())).unwrap_or_default());
    println!("{} {name}: {} interleavings, preemptions {}, {:.1?}{}", if why.is_none() { "ok    " } else { "FAILED" }, n.load(SeqCst), bound.map_or("not bounded".into(), |b| format!("<= {b}")), s.elapsed(), why.map_or(String::new(), |w| format!(" [{}]", w.lines().next().unwrap_or(""))));
}
#[cfg(feature = "loom")]
fn main() {
    if std::env::args().nth(1).as_deref() == Some("broken") {
        check("BROKEN COPY two callers, 1 place".into(), None, || broken_copy::two(1, 0, 1, 0));
        return;
    }
    for places in [1, 2] { for second in [0u8, 1, 2] { for fail in 0..4u32 { for step in [1, 0] {
        if step == 0 && fail != 0 { continue }
        check(format!("two callers, second {}, {places} place(s), failed starts {fail:02b}, clock step {step}", ["awaits", "leaves", "panics"][second as usize]), None, move || real::two(places, fail, step, second));
    } } } }
    for places in [1, 2] { for fail in 0..8u32 { check(format!("two held unpolled, third awaited, {places} place(s), failed starts {fail:03b}"), None, move || real::unpolled(places, fail)); } }
    for places in [1, 2] { for fail in 0..8u32 { check(format!("three calls of two callers, {places} place(s), failed starts {fail:03b}"), Some(3), move || real::three(places, fail)); } }
}
#[cfg(feature = "shuttle")]
fn main() {
    let n: usize = std::env::args().nth(1).and_then(|x| x.parse().ok()).unwrap_or(200_000);
    let s = std::time::Instant::now();
    if std::env::args().nth(2).is_some() { shuttle::check_random(broken_copy::many, n); println!("the broken copy passed?!"); return; }
    shuttle::check_random(real::many, n);
    println!("shuttle random: {n} schedules ok, {:.1?}", s.elapsed());
    shuttle::check_pct(real::many, n, 4);
    println!("shuttle PCT depth 4: {n} schedules ok, {:.1?}; starts that failed in both: {}", s.elapsed(), shim::IN_PLACE.get());
}
