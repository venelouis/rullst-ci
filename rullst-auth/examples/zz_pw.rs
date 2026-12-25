#![allow(warnings)]
//! Review harness: sign-ins under a burst.
use rullst_auth::{hash_password, hash_password_async, verify_password, verify_password_async};
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

fn status(key: &str) -> usize { std::fs::read_to_string("/proc/self/status").unwrap_or_default().lines().find(|l| l.starts_with(key)).and_then(|l| l.split_whitespace().nth(1)?.parse().ok()).unwrap_or(0) }
fn cpu() -> Duration { let s = std::fs::read_to_string("/proc/self/stat").unwrap(); let f: Vec<&str> = s.rsplit(')').next().unwrap().split_whitespace().collect(); Duration::from_millis(10 * (f[11].parse::<u64>().unwrap() + f[12].parse::<u64>().unwrap())) }
struct MaxPoll<F>(Pin<Box<F>>, Duration);
impl<F: Future> Future for MaxPoll<F> { type Output = (F::Output, Duration); fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> { let s = Instant::now(); let r = self.0.as_mut().poll(cx); self.1 = self.1.max(s.elapsed()); r.map(|r| (r, self.1)) } }
fn med(mut v: Vec<Duration>) -> String { if v.is_empty() { return "none".into() } v.sort(); let n = v.len(); format!("p50 {:8.2?} p99 {:8.2?} max {:8.2?}", v[n / 2], v[n * 99 / 100], v[n - 1]) }
fn mean(v: &[Duration]) -> f64 { v.iter().map(|d| d.as_secs_f64()).sum::<f64>() / v.len() as f64 * 1e3 }
fn hash() -> &'static str { static H: std::sync::OnceLock<String> = std::sync::OnceLock::new(); H.get_or_init(|| hash_password("correct horse").unwrap()) }

struct Sampler(Arc<AtomicBool>, std::thread::JoinHandle<(usize, usize)>);
fn sampler() -> Sampler { let s = Arc::new(AtomicBool::new(false)); let t = s.clone(); Sampler(s, std::thread::spawn(move || { let (mut r, mut n) = (0, 0); while !t.load(SeqCst) { r = r.max(status("VmRSS:")); n = n.max(status("Threads:")); std::thread::sleep(Duration::from_millis(1)); } (r / 1024, n - 1) })) }
impl Sampler { fn end(self) -> (usize, usize) { self.0.store(true, SeqCst); self.1.join().unwrap() } }
/// A tiny task that arrives every 2 ms, timed from its arrival.
struct Tiny(Arc<AtomicBool>, tokio::sync::mpsc::UnboundedReceiver<Duration>);
fn tiny() -> Tiny { let (tx, rx) = tokio::sync::mpsc::unbounded_channel(); let s = Arc::new(AtomicBool::new(false)); let (t, rt) = (s.clone(), tokio::runtime::Handle::current()); std::thread::spawn(move || while !t.load(SeqCst) { let (tx, i) = (tx.clone(), Instant::now()); rt.spawn(async move { let _ = tx.send(i.elapsed()); }); std::thread::sleep(Duration::from_millis(2)); }); Tiny(s, rx) }
impl Tiny { async fn end(mut self) -> String { self.0.store(true, SeqCst); let mut v = vec![]; while let Some(d) = self.1.recv().await { v.push(d) } med(v) } }

async fn one(l: &str) {
    let h = hash(); let (mut a, mut b) = (vec![], vec![]); let c0 = cpu();
    for i in 0..300 { let s = Instant::now(); let (ok, d) = MaxPoll(Box::pin(verify_password_async("correct horse", h)), Duration::ZERO).await; assert!(ok); a.push(s.elapsed()); b.push(d); if i % 3 == 0 { tokio::time::sleep(Duration::from_millis(3)).await } }
    let mut sync = vec![]; for _ in 0..60 { let s = Instant::now(); assert!(verify_password("correct horse", h)); sync.push(s.elapsed()); }
    println!("one {l:5} at a time: {} | holds its worker {} | synchronous {}", med(a), med(b), med(sync));
}
async fn burst(l: &str, n: usize) {
    let h = hash(); let c0 = cpu(); let (sam, t) = (sampler(), tiny()); let s0 = Instant::now();
    let hs: Vec<_> = (0..n).map(|_| tokio::spawn(async move { let s = Instant::now(); let (ok, d) = MaxPoll(Box::pin(verify_password_async("correct horse", h)), Duration::ZERO).await; assert!(ok); (s.elapsed(), d) })).collect();
    let (mut a, mut b) = (vec![], vec![]); for h in hs { let (x, y) = h.await.unwrap(); a.push(x); b.push(y) }
    let el = s0.elapsed(); let (rss, th) = sam.end(); let c = cpu() - c0;
    tokio::time::sleep(Duration::from_secs(1)).await;
    println!("burst {l:5} {n:5} sign-ins: {:6.1}/s in {el:.2?}, {} | cpu each {:.1?} | peak RSS {rss} MB, 1 s later {} MB | threads {th} | hold {} | tiny {}", n as f64 / el.as_secs_f64(), med(a), c / n as u32, status("VmRSS:") / 1024, med(b), t.end().await);
}
/// Sign-ins that arrive at `load` times what the CPUs can do.
async fn open(l: &str, load: f64, secs: u64) {
    let h = hash(); let s = Instant::now(); for _ in 0..20 { verify_password("x", h); } let each = s.elapsed() / 20;
    let cpus = std::thread::available_parallelism().unwrap().get();
    let gap = each.div_f64(cpus as f64 * load); let n = (secs as f64 / gap.as_secs_f64()) as usize;
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel(); let rt = tokio::runtime::Handle::current(); let t = tiny();
    std::thread::spawn(move || { let s0 = Instant::now(); for i in 0..n { if let Some(d) = (s0 + gap * i as u32).checked_duration_since(Instant::now()) { std::thread::sleep(d) } let (tx, s) = (tx.clone(), Instant::now()); rt.spawn(async move { assert!(verify_password_async("correct horse", h).await); let _ = tx.send(s.elapsed()); }); } });
    let mut v = vec![]; while let Some(d) = rx.recv().await { v.push(d) }
    println!("open {l:5} load {load}: {n} sign-ins in {secs} s ({each:.1?} each alone) {} | tiny {}", med(v), t.end().await);
}
/// A known account's wrong password and an unknown account, as the recovery registry does them.
async fn known(l: &str, load: usize) {
    let h = hash(); let stop = Arc::new(AtomicBool::new(false));
    let hs: Vec<_> = (0..load).map(|_| { let s = stop.clone(); tokio::spawn(async move { while !s.load(SeqCst) { verify_password_async("other", h).await; } }) }).collect();
    let (mut a, mut b) = (vec![], vec![]);
    for i in 0..400 { let known = (i ^ (i >> 1)) & 1 == 0; let s = Instant::now(); if known { assert!(!verify_password_async("wrong", h).await); a.push(s.elapsed()) } else { hash_password_async("wrong").await.unwrap(); b.push(s.elapsed()) } }
    stop.store(true, SeqCst); for h in hs { h.await.unwrap(); }
    let (x, y) = (mean(&a), mean(&b)); a.sort(); b.sort();
    println!("known {l:5} next to {load:2} others: known mean {x:.2} ms p50 {:.2?} | unknown mean {y:.2} ms p50 {:.2?} | difference of the medians {:+.1} us", a[a.len() / 2], b[b.len() / 2], (b[b.len() / 2].as_secs_f64() - a[a.len() / 2].as_secs_f64()) * 1e6);
}
/// Completion order of calls that arrive one after the other.
async fn order(l: &str) {
    let h = hash(); let seen = Arc::new(std::sync::Mutex::new(vec![]));
    let mut calls: Vec<_> = (0..64usize).map(|i| { let s = seen.clone(); Box::pin(async move { verify_password_async("x", h).await; s.lock().unwrap().push(i) }) }).collect();
    futures_util::future::join_all(calls).await;
    let v = seen.lock().unwrap().clone(); let d = v.iter().enumerate().map(|(at, i)| at.abs_diff(*i)).max().unwrap();
    println!("order {l:5}: 64 calls, the furthest from its arrival place by {d}");
}
/// Copies of a password in this process's memory while its calls wait and after they left.
async fn left(l: &str) {
    let h = hash(); let marker: Vec<u8> = b"\x2a\x2b\x0e\x2f\x31\x3b\x32\x2a\x0e\x2d\x3f\x2d\x2d\x29\x31\x2c\x3a".iter().map(|b| b ^ 0x5e).collect();
    let count = |m: &[u8]| { use std::io::{Read, Seek, SeekFrom}; let mut n = 0; let mut f = std::fs::File::open("/proc/self/mem").unwrap(); for line in std::fs::read_to_string("/proc/self/maps").unwrap().lines() { let mut p = line.split_whitespace(); let (r, perm) = (p.next().unwrap(), p.next().unwrap()); if !perm.starts_with("rw") || line.contains("[v") { continue } let (a, b) = r.split_once('-').unwrap(); let (a, b) = (u64::from_str_radix(a, 16).unwrap(), u64::from_str_radix(b, 16).unwrap()); let mut at = a; while at < b { let mut buf = vec![0u8; ((b - at) as usize).min(1 << 20)]; if f.seek(SeekFrom::Start(at)).is_err() || f.read_exact(&mut buf).is_err() { break } n += buf.windows(m.len()).filter(|w| *w == m).count(); at += buf.len() as u64; } } n };
    let busy: Vec<_> = (0..24).map(|_| tokio::spawn(async move { verify_password_async("busy", h).await })).collect();
    tokio::time::sleep(Duration::from_millis(5)).await;
    let mut calls: Vec<_> = (0..200).map(|_| Box::pin(verify_password_async(String::from_utf8(marker.clone()).unwrap(), h))).collect();
    for c in &mut calls { assert!(c.as_mut().poll(&mut Context::from_waker(Waker::noop())).is_pending()); }
    let waiting = count(&marker); let s = Instant::now(); drop(calls); let d = s.elapsed(); let after = count(&marker);
    for b in busy { b.await.unwrap(); }
    let s = Instant::now(); verify_password_async("x", h).await;
    println!("left {l:5}: 200 waiting calls, {waiting} copies of the password; dropped in {d:.1?}, then {after} copies (freed memory is not cleared); the next sign-in {:.1?}", s.elapsed());
}
/// Callers that leave: 20,000 that wait 0 to 60 ms.
async fn leave(l: &str) {
    let h = hash(); let t = tiny(); let s = Instant::now();
    let hs: Vec<_> = (0..200u64).map(|i| tokio::spawn(async move { for j in 0..100u64 { let _ = tokio::time::timeout(Duration::from_micros((i * 7919 + j * 104729) % 60000), verify_password_async("x", h)).await; } })).collect();
    for h in hs { h.await.unwrap(); }
    let el = s.elapsed(); let s = Instant::now(); assert!(verify_password_async("correct horse", h).await);
    println!("leave {l:5}: 20,000 callers left within 60 ms in {el:.1?}; the next sign-in {:.1?} | tiny {}", s.elapsed(), t.end().await);
}
/// `n` sign-ins at once in a small container: how many got an answer.
async fn small(l: &str, n: usize) {
    let h = hash();     let hs: Vec<_> = (0..n).map(|_| tokio::spawn(async move { let s = Instant::now(); let (r, d) = MaxPoll(Box::pin(verify_password_async("correct horse", h)), Duration::ZERO).await; (r, s.elapsed(), d) })).collect();
    let (mut ok, mut no, mut bad, mut a, mut b) = (0, 0, 0, vec![], vec![]);
    for h in hs { match h.await { Ok((r, x, y)) => { if r { ok += 1 } else { no += 1 } a.push(x); b.push(y) } Err(_) => bad += 1 } }
    println!("small {l:5}: {n} correct passwords: accepted {ok}, REFUSED {no}, panicked {bad} | {} | holds its worker {} | peak RSS {} MB", med(a), med(b), status("VmHWM:") / 1024);
}
fn main() {
    let a: Vec<String> = std::env::args().collect(); let l = a[2].clone();
    let x = a.get(3).and_then(|x| x.parse::<f64>().ok()).unwrap_or(0.0);
    if a[1] == "paused" {
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().start_paused(true).build().unwrap();
        return rt.block_on(async { let h = hash(); println!("paused {l:5}: timeout of 30 s around a sign-in under a paused clock: {:?}", tokio::time::timeout(Duration::from_secs(30), verify_password_async("correct horse", h)).await) });
    }
    let w = std::env::var("WORKERS").ok().and_then(|x| x.parse().ok()).unwrap_or(4);
    let pool = std::env::var("POOL").ok().and_then(|x| x.parse().ok()).unwrap_or(512);
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(w).max_blocking_threads(pool).enable_all().build().unwrap();
    rt.block_on(rt.spawn(async move { let l = l.as_str(); match a[1].as_str() {
        "one" => one(l).await, "burst" => burst(l, x as usize).await, "open" => open(l, x, 10).await, "known" => known(l, x as usize).await,
        "order" => order(l).await, "left" => left(l).await, "leave" => leave(l).await, "small" => small(l, x as usize).await, "exit" => { let h = hash(); for _ in 0..16 { tokio::spawn(verify_password_async("x", h)); } tokio::time::sleep(Duration::from_micros((x * 1000.0) as u64)).await } _ => panic!(),
    } })).unwrap();
}
