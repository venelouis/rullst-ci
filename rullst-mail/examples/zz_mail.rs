#![allow(warnings)]
use rullst_mail::*;
use std::time::{Duration, Instant};
fn main() {
    let l = std::env::args().nth(1).unwrap();
    let a = Attachment::new("notes.txt", vec![b'a'; 4 << 20], "text/plain");
    let rt = tokio::runtime::Builder::new_current_thread().enable_all().start_paused(true).build().unwrap();
    let r = rt.block_on(async { tokio::time::timeout(Duration::from_secs(30), LocalAttachmentInspector::strict().inspect(&a)).await });
    println!("paused {l:5}: timeout of 30 s around a 4 MiB scan under a paused clock: {r:?}");
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(4).enable_all().build().unwrap();
    rt.block_on(async { let s = Instant::now(); let hs: Vec<_> = (0..200).map(|_| { let a = a.clone(); tokio::spawn(async move { LocalAttachmentInspector::strict().inspect(&a).await.unwrap() }) }).collect(); for h in hs { h.await.unwrap() } println!("scan {l:5}: 200 x 4 MiB in {:.1?}, peak {} KB", s.elapsed(), std::fs::read_to_string("/proc/self/status").unwrap().lines().find(|l| l.starts_with("VmHWM")).unwrap()); });
}
