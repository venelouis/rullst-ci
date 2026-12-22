//! Scripted loopback relay: one reply per command, full transcripts.
use super::{SmtpDriver, SmtpReuse, build_smtp_message};
use crate::{DeliveryPipeline, MailDriver, Message};
use lettre::transport::smtp::client::{Certificate, Tls};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::io::{AsyncBufReadExt, AsyncRead, AsyncWrite, AsyncWriteExt, BufStream};
use tokio_rustls::{TlsAcceptor, rustls};

/// (session from 1, message in the session from 1, stage) -> bytes, close after
type Behave = Arc<dyn Fn(usize, usize, &str) -> Option<(String, bool)> + Send + Sync>;
#[derive(Default)]
struct Log {
    sessions: Mutex<Vec<String>>,
    contents: Mutex<Vec<(String, String)>>, // subject, reply
    open: AtomicUsize,
    most: AtomicUsize,
}
struct Raw { port: u16, log: Arc<Log>, root: Certificate }

fn raw(port: u16, implicit: bool, hold: u64, behave: Behave) -> Raw {
    let signed = rcgen::generate_simple_self_signed(vec!["127.0.0.1".to_string()]).unwrap();
    let root = Certificate::from_der(signed.cert.der().to_vec()).unwrap();
    let tls = rustls::ServerConfig::builder_with_provider(Arc::new(rustls::crypto::aws_lc_rs::default_provider()))
        .with_safe_default_protocol_versions().unwrap().with_no_client_auth()
        .with_single_cert(vec![signed.cert.der().clone()], rustls::pki_types::PrivateKeyDer::Pkcs8(signed.signing_key.serialize_der().into())).unwrap();
    let acceptor = TlsAcceptor::from(Arc::new(tls));
    let log = Arc::new(Log::default());
    let (tx, rx) = std::sync::mpsc::channel();
    let shared = Arc::clone(&log);
    std::thread::spawn(move || {
        tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap().block_on(async move {
            let listener = tokio::net::TcpListener::bind(("127.0.0.1", port)).await.unwrap();
            tx.send(listener.local_addr().unwrap().port()).unwrap();
            loop {
                let (stream, _) = listener.accept().await.unwrap();
                stream.set_nodelay(true).unwrap();
                let (acceptor, log, behave) = (acceptor.clone(), Arc::clone(&shared), Arc::clone(&behave));
                let n = { let mut s = log.sessions.lock().unwrap(); s.push(String::new()); s.len() };
                log.most.fetch_max(log.open.fetch_add(1, SeqCst) + 1, SeqCst);
                tokio::spawn(async move {
                    let _: Option<()> = async {
                        if implicit {
                            let s = BufStream::new(acceptor.accept(stream).await.ok()?);
                            talk(s, n, true, hold, &log, &behave).await?;
                        } else {
                            let s = talk(BufStream::new(stream), n, true, hold, &log, &behave).await?;
                            let s = BufStream::new(acceptor.accept(s.into_inner()).await.ok()?);
                            log.sessions.lock().unwrap()[n - 1].push_str("<TLS>\n");
                            talk(s, n, false, hold, &log, &behave).await?;
                        }
                        Some(())
                    }.await;
                    log.open.fetch_sub(1, SeqCst);
                });
            }
        });
    });
    Raw { port: rx.recv().unwrap(), log, root }
}

/// Returns the stream when STARTTLS was accepted.
async fn talk<S: AsyncRead + AsyncWrite + Unpin>(mut s: BufStream<S>, n: usize, greet: bool, hold: u64, log: &Log, behave: &Behave) -> Option<BufStream<S>> {
    if greet { s.write_all(b"220 raw\r\n").await.ok()?; s.flush().await.ok()?; }
    let mut encrypted = !greet;
    let (mut message, mut in_content, mut subject) = (0, false, String::new());
    loop {
        let mut line = String::new();
        if s.read_line(&mut line).await.ok()? == 0 { return None; }
        log.sessions.lock().unwrap()[n - 1].push_str(&line);
        let text = line.trim_end();
        if in_content {
            if let Some(v) = text.strip_prefix("Subject: ") { subject = v.to_string(); }
            if text != "." { continue; }
        }
        let stage = if in_content { "CONTENT" } else { text.split([' ', ':']).next().unwrap() };
        if stage == "MAIL" { message += 1; }
        let current = if stage == "NOOP" { message + 1 } else { message };
        let default = match stage {
            "EHLO" if encrypted || n == 0 => "250-raw\r\n250 AUTH PLAIN",
            "EHLO" => "250-raw\r\n250-STARTTLS\r\n250 AUTH PLAIN",
            "STARTTLS" => "220 go", "AUTH" => "235 ok", "DATA" => "354 go", "QUIT" => "221 bye", _ => "250 ok",
        };
        let scripted = behave(n, current, stage);
        let (reply, end) = scripted.unwrap_or((format!("{default}\r\n"), false));
        if stage == "CONTENT" {
            if hold > 0 { tokio::time::sleep(Duration::from_millis(hold)).await; }
            log.contents.lock().unwrap().push((subject.clone(), reply.trim().to_string()));
        }
        in_content = stage == "DATA" && reply.starts_with("354");
        s.write_all(reply.as_bytes()).await.ok()?;
        s.flush().await.ok()?;
        if end || stage == "QUIT" { return None; }
        if stage == "STARTTLS" { encrypted = true; let _ = encrypted; return Some(s); }
    }
}

fn driver(raw: &Raw) -> SmtpDriver {
    let mut d = SmtpDriver::try_new("127.0.0.1", raw.port, Some("ada".into()), Some("correct horse".into())).unwrap();
    d.extra_root = Some(raw.root.clone());
    d
}
fn mail(subject: &str) -> Message {
    Message::new().from("team@example.com").to("ada@example.com").subject(subject).text("body")
}
fn plain() -> Behave { Arc::new(|_, _, _| None) }

#[tokio::test]
async fn zz_reply_matrix() {
    let replies: [(&str, &str, bool); 12] = [
        ("421", "421 closing\r\n", true), ("450", "450 later\r\n", false), ("451", "451 later\r\n", false),
        ("452", "452 full\r\n", false), ("550", "550 no\r\n", false), ("354", "354 what\r\n", false),
        ("251", "251 fine\r\n", false), ("drop", "", true), ("partial", "250-first\r\n", true), ("half", "25", true),
        ("extra421", "@OK421 idle\r\n", false), ("garbage", "hello\r\n", false),
    ];
    let mut bad = 0;
    for stage in ["NOOP", "MAIL", "RCPT", "DATA", "CONTENT"] {
        for (name, reply, end) in replies {
            let good = if stage == "DATA" { "354 go\r\n" } else { "250 ok\r\n" };
            let reply = reply.replace("@OK", good);
            let mut line = String::new();
            for (mode, session, message) in [("default", 1, 1), ("reuse-1st", 1, 1), ("reuse-2nd", 1, 2)] {
                if mode != "reuse-2nd" && stage == "NOOP" { continue; }
                let r2 = reply.clone();
                let relay = raw(0, false, 0, Arc::new(move |s, m, st| (s == session && m == message && st == stage).then(|| (r2.clone(), end))));
                let mut d = driver(&relay);
                if mode != "default" { d = d.with_connection_reuse(SmtpReuse::new()); }
                if message == 2 { d.send(&mail("first")).await.unwrap(); }
                let result = d.send(&mail("probe")).await;
                let after = d.send(&mail("after")).await;
                let contents = relay.log.contents.lock().unwrap().clone();
                let copies: Vec<_> = contents.iter().filter(|(s, _)| s == "probe").map(|(_, r)| r.clone()).collect();
                let accepted = copies.last().is_some_and(|r| r.starts_with("25"));
                let wrong = copies.len() > 1 || (result.is_ok() && !accepted) || after.is_err();
                bad += usize::from(wrong);
                line += &format!(" | {mode}: {} copies={} sessions={}{}", match &result { Ok(()) => "Ok".into(), Err(e) => format!("{e:?}").chars().take(48).collect::<String>() }, copies.len(), relay.log.sessions.lock().unwrap().len(), if wrong { " <<<WRONG" } else { "" });
            }
            println!("M {stage:7} {name:8}{line}");
        }
    }
    println!("M total wrong {bad}");
}

#[tokio::test]
async fn zz_doubled_354_then_refusal() {
    for reuse in [false, true] {
        let relay = raw(0, false, 0, Arc::new(|_, m, st| match (m, st) { (1, "DATA") => Some(("354 go\r\n354 go\r\n".into(), false)), (1, "CONTENT") => Some(("550 refused\r\n".into(), false)), _ => None }));
        let mut d = driver(&relay);
        if reuse { d = d.with_connection_reuse(SmtpReuse::new()); }
        println!("D reuse={reuse}: {:?}; next {:?}; relay saw {:?}", d.send(&mail("probe")).await, d.send(&mail("next")).await, relay.log.contents.lock().unwrap());
    }
}

#[tokio::test]
async fn zz_starttls_missing_on_the_second_connection() {
    let relay = raw(0, false, 0, Arc::new(|s, _, st| match (s, st) { (1, "CONTENT") => Some(("250 ok\r\n".into(), true)), (s, "EHLO") if s > 1 => Some(("250-raw\r\n250 AUTH PLAIN\r\n".into(), false)), _ => None }));
    let d = driver(&relay).with_connection_reuse(SmtpReuse::new());
    let a = d.send(&mail("1")).await; let b = d.send(&mail("2")).await;
    println!("S {a:?} {b:?}\nS second session: {:?}", relay.log.sessions.lock().unwrap()[1]);
    let relay = raw(0, false, 0, Arc::new(|_, _, st| (st == "STARTTLS").then(|| ("220 go\r\n250 injected\r\n".into(), false))));
    println!("S injected: {:?} {:?}", driver(&relay).with_connection_reuse(SmtpReuse::new()).send(&mail("1")).await, relay.log.sessions.lock().unwrap());
}

fn normal(text: &str) -> String {
    text.lines().filter(|l| !l.starts_with("Date:") && !l.starts_with("Message-ID")).collect::<Vec<_>>().join("\n")
}

#[tokio::test]
async fn zz_dialogue_of_main_default_and_reuse() {
    use lettre::{AsyncSmtpTransport, AsyncTransport, Tokio1Executor, transport::smtp::authentication::Credentials};
    for port in [0, 465] {
        let relay = raw(port, port == 465, 0, plain());
        let d = driver(&relay);
        // The transport exactly as on main, plus the fixture's certificate.
        let builder = if port == 465 { AsyncSmtpTransport::<Tokio1Executor>::relay("127.0.0.1") } else { AsyncSmtpTransport::<Tokio1Executor>::starttls_relay("127.0.0.1") };
        let mut builder = builder.unwrap().port(relay.port);
        builder = builder.tls(if port == 465 { Tls::Wrapper(d.tls_parameters().unwrap()) } else { Tls::Required(d.tls_parameters().unwrap()) });
        let transport = builder.credentials(Credentials::new("ada".into(), "correct horse".into())).build();
        let m = mail("same"); let prepared = DeliveryPipeline::prepare(&m).unwrap();
        transport.send(build_smtp_message(prepared.message()).unwrap()).await.unwrap();
        println!("T {port} default path send: {:?}", d.send(&m).await);
        let r = driver(&relay).with_connection_reuse(SmtpReuse::new());
        for _ in 0..3 { r.send(&m).await.unwrap(); }
        tokio::time::sleep(Duration::from_millis(100)).await;
        let s = relay.log.sessions.lock().unwrap().clone();
        println!("T {port} sessions {} opened by reuse {}; main==default {}; reuse starts with main minus QUIT {}", s.len(), r.connections_opened(), normal(&s[0]) == normal(&s[1]), s.get(2).is_some_and(|x| normal(x).starts_with(normal(&s[0]).trim_end_matches("QUIT"))));
        println!("T {port} commands of reuse: {:?}", s.last().unwrap().lines().filter(|l| ["EHLO", "AUTH", "NOOP", "MAIL", "RCPT", "DATA", "QUIT", "START", "RSET"].iter().any(|c| l.starts_with(c))).map(|l| l.split([' ', ':']).next().unwrap()).collect::<Vec<_>>());
    }
}

#[test]
fn zz_cancel_and_runtime_stress() {
    let relay = raw(0, false, 2, plain());
    let d = Arc::new(driver(&relay).with_connection_reuse(SmtpReuse::new().max_connections(3).unwrap()));
    let ok = Arc::new(AtomicUsize::new(0));
    let threads: Vec<_> = (0..4).map(|t: u64| {
        let (d, ok) = (Arc::clone(&d), Arc::clone(&ok));
        std::thread::spawn(move || for round in 0..6u64 {
            let rt = if t % 2 == 0 { tokio::runtime::Builder::new_current_thread().enable_all().build() } else { tokio::runtime::Builder::new_multi_thread().worker_threads(2).enable_all().build() }.unwrap();
            rt.block_on(async {
                let tasks: Vec<_> = (0..25u64).map(|i| { let (d, ok) = (Arc::clone(&d), Arc::clone(&ok)); tokio::spawn(async move {
                    let m = mail(&format!("{t}-{round}-{i}"));
                    let delay = Duration::from_millis((i * 7 + t * 3 + round) % 40);
                    match i % 5 {
                        0 => { let _ = tokio::time::timeout(delay, d.send(&m)).await; }
                        1 => tokio::select! { _ = d.send(&m) => {}, _ = tokio::time::sleep(delay) => panic!("in between") },
                        _ => { d.send(&m).await.unwrap(); ok.fetch_add(1, SeqCst); }
                    }
                }) }).collect();
                for task in tasks { let _ = task.await; }
            });
        })
    }).collect();
    for t in threads { t.join().unwrap(); }
    let mut seen = std::collections::BTreeMap::new();
    for (s, _) in relay.log.contents.lock().unwrap().iter() { *seen.entry(s.clone()).or_insert(0) += 1; }
    println!("C uncancelled ok {} of 360; duplicates {}; sessions {}; most open at relay {}", ok.load(SeqCst), seen.values().filter(|n| **n > 1).count(), relay.log.sessions.lock().unwrap().len(), relay.log.most.load(SeqCst));
    let rt = tokio::runtime::Runtime::new().unwrap();
    rt.block_on(async {
        let hold = raw(0, false, 200, plain()); let _ = &hold;
        let started = std::time::Instant::now();
        let sends = (0..3).map(|_| { let d = Arc::clone(&d); tokio::spawn(async move { d.send(&mail("end")).await }) }).collect::<Vec<_>>();
        for s in sends { s.await.unwrap().unwrap(); }
        println!("C three sends afterwards: {:?}", started.elapsed());
    });
    drop(rt); // idle connections outlive their runtime
    let rt = tokio::runtime::Runtime::new().unwrap();
    println!("C on a new runtime {:?}", rt.block_on(d.send(&mail("new"))));
    drop(rt); drop(d); println!("C driver dropped outside a runtime");
}
