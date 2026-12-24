use rullst_ai::{AiClient, Message, providers::openai::OpenAiProvider};
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::SeqCst};
use std::time::{Duration, Instant};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt};
static DONE: AtomicUsize = AtomicUsize::new(0);
static STOP: AtomicBool = AtomicBool::new(false);
fn slow() -> String {
    let head = format!("\u{200d}\u{1}{}", "![a ".repeat(63));
    format!(
        "{head}{}\n\n[l]: /x\n\n- a\n> q\n\nz\n",
        "[a]:\"t\"\n".repeat((65536 - 300) / 8)
    )
}
fn ask(c: &mut BufReader<TcpStream>, m: &str) -> Duration {
    let s = Instant::now();
    c.get_mut().write_all(m.as_bytes()).unwrap();
    let mut l = String::new();
    c.read_line(&mut l).unwrap();
    s.elapsed()
}
fn main() {
    let label = std::env::args().nth(1).unwrap();
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(4)
        .enable_all()
        .build()
        .unwrap();
    let slow: &'static str = slow().leak();
    let client = AiClient::new(OpenAiProvider::new("mock_key"));
    let prose = "The quick brown fox isn't in a hurry; it reads the release notes, then writes a summary for the team. ".repeat(100);
    for bytes in [60usize, 1000, 2000, 3000, 8000] {
        let c = client.clone();
        let t = prose[..bytes].to_string();
        let v = rt
            .block_on(rt.spawn(async move {
                let mut v = vec![];
                for _ in 0..4000 {
                    let s = Instant::now();
                    std::hint::black_box(c.prompt(&t).await.unwrap());
                    v.push(s.elapsed());
                }
                v.sort();
                (v[2000], v[3960])
            }))
            .unwrap();
        println!("{label:6} prompt {bytes:5} B p50 {:?} p99 {:?}", v.0, v.1);
    }
    let l = rt
        .block_on(tokio::net::TcpListener::bind("127.0.0.1:0"))
        .unwrap();
    let addr = l.local_addr().unwrap();
    rt.spawn(async move {
        loop {
            let (s, _) = l.accept().await.unwrap();
            s.set_nodelay(true).unwrap();
            let client = client.clone();
            tokio::spawn(async move {
                let (r, mut w) = s.into_split();
                let mut r = tokio::io::BufReader::new(r);
                let mut line = String::new();
                loop {
                    line.clear();
                    if r.read_line(&mut line).await.unwrap_or(0) == 0 {
                        return;
                    }
                    if line.starts_with('C') {
                        let x = client
                            .chat()
                            .message(Message::assistant(slow).stored())
                            .user("next")
                            .send()
                            .await;
                        std::hint::black_box(&x).as_ref().unwrap();
                    }
                    if w.write_all(b"ok\n").await.is_err() {
                        return;
                    }
                }
            });
        }
    });
    let conn = || {
        let s = TcpStream::connect(addr).unwrap();
        s.set_nodelay(true).unwrap();
        BufReader::new(s)
    };
    for n in [0usize, 1, 8, 64] {
        STOP.store(false, SeqCst);
        DONE.store(0, SeqCst);
        let hs: Vec<_> = (0..n)
            .map(|_| {
                let mut c = conn();
                std::thread::spawn(move || {
                    while !STOP.load(SeqCst) {
                        ask(&mut c, "C\n");
                        DONE.fetch_add(1, SeqCst);
                    }
                })
            })
            .collect();
        std::thread::sleep(Duration::from_millis(300));
        DONE.store(0, SeqCst);
        // 16 idle-ish connections, so pings are spread over the workers.
        let start = Instant::now();
        let mut ps: Vec<_> = (0..16).map(|_| conn()).collect();
        let mut v = vec![];
        let mut i = 0;
        while start.elapsed() < Duration::from_secs(5) {
            v.push(ask(&mut ps[i % 16], "P\n"));
            i += 1;
            std::thread::sleep(Duration::from_millis(1));
        }
        let secs = start.elapsed().as_secs_f64();
        let done = DONE.load(SeqCst);
        STOP.store(true, SeqCst);
        for h in hs {
            h.join().unwrap();
        }
        v.sort();
        let q = |p: f64| v[((v.len() - 1) as f64 * p) as usize];
        println!(
            "{label:6} slow={n:2} ping n={} p50 {:.2?} p99 {:.2?} max {:.2?} | slow chats/s {:.1}",
            v.len(),
            q(0.5),
            q(0.99),
            q(1.0),
            done as f64 / secs
        );
    }
}
