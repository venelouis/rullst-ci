// Throwaway review probes against real servers, each in its own process.
#![allow(clippy::unwrap_used, clippy::expect_used)]
use axum::http::StatusCode;
use axum::routing::get;
use rullst_core::realtime::{Channel, RealtimeSse, RealtimeSseConfig};
use rullst_core::server::Server;
use rullst_security::*;
use std::process::Command;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

const KEY: &str = "REVIEW_SCENARIO";

async fn raw(port: u16, request: &[u8]) -> String {
    let mut stream = loop {
        match tokio::net::TcpStream::connect(("127.0.0.1", port)).await {
            Ok(stream) => break stream,
            Err(_) => tokio::time::sleep(Duration::from_millis(20)).await,
        }
    };
    stream.write_all(request).await.unwrap();
    let mut answer = Vec::new();
    let _ = tokio::time::timeout(Duration::from_secs(5), stream.read_to_end(&mut answer)).await;
    String::from_utf8_lossy(&answer).lines().next().unwrap_or_default().to_string()
}

fn targets() -> Vec<Vec<u8>> {
    let mut all: Vec<Vec<u8>> = [
        "GET /x?token=QUERYSECRET HTTP/1.1",
        "GET /%0a[HTTP]%20GET%20/fake%20-%3E%20200 HTTP/1.1",
        "GET http://user:PASSSECRET@127.0.0.1/abs HTTP/1.1",
        "OPTIONS * HTTP/1.1",
        "CONNECT example.test:443 HTTP/1.1",
        "GET //static/x HTTP/1.1",
        "GET /static/../etc/passwd HTTP/1.1",
        "GET /static%2fx HTTP/1.1",
        "HEAD /missing HTTP/1.1",
        "BREW /missing HTTP/1.1",
        "GET /static HTTP/1.1",
        "GET /static/ HTTP/1.1",
    ]
    .iter()
    .map(|line| line.as_bytes().to_vec())
    .collect();
    all.push(b"GET /\xc2\x9b31m HTTP/1.1".to_vec());
    all.push(b"GET /\xff\xfe HTTP/1.1".to_vec());
    all.push([b"GET /".as_slice(), "L".repeat(6_000).as_bytes(), b" HTTP/1.1"].concat());
    for line in &mut all {
        line.extend_from_slice(b"\r\nHost: 127.0.0.1\r\nUser-Agent: Mozilla/5.0\r\nConnection: close\r\n\r\n");
    }
    all
}

#[tokio::test(flavor = "multi_thread")]
async fn scenario() {
    let Ok(scenario) = std::env::var(KEY) else { return };
    let sse = RealtimeSse::new(RealtimeSseConfig::new().with_max_lifetime(Duration::from_secs(1)));
    let flood = Arc::new(Channel::new("flood", 512));
    let events = sse.clone();
    let mut app = axum::Router::new().route("/", get(|| async { "home" })).route(
        "/flood",
        get(move || async move {
            let receiver = flood.subscribe();
            let payload = "x".repeat(60 * 1024);
            for _ in 0..512 {
                flood.broadcast("tick", &payload).unwrap();
            }
            events.subscribe(receiver)
        }),
    );
    let trap = || HoneypotLayer::new(HoneypotState::new(vec!["/old-admin".to_string()]));
    app = match scenario.as_str() {
        "log-own" => app.fallback(|| async { StatusCode::NOT_FOUND }),
        "log-mount" => app,
        "layers" => app
            .fallback(|| async { StatusCode::NOT_FOUND })
            .layer(DlpResponseLayer)
            .layer(CspSecurityLayer)
            .layer(RaspSecurityLayer)
            .layer(axum::middleware::from_fn(rate_limit_middleware))
            .layer(HoneypotLayer::new(HoneypotState::default())),
        // A trap that is a route of the application: the layer sees it.
        "routed-trap" => app
            .route("/old-admin", get(|| async { StatusCode::NOT_FOUND }))
            .layer(trap()),
        // The layer guards another router of the process.
        "other-router" => {
            let _other: axum::Router = axum::Router::new().fallback(|| async { "x" }).layer(trap());
            app
        }
        // The layer is only on routes.
        "route-layer" => app.route_layer(trap()),
        // Wildcard that does not match the traps.
        "deep-wildcard" => app
            .route("/{a}/{*rest}", get(|| async { StatusCode::NOT_FOUND }))
            .layer(HoneypotLayer::new(HoneypotState::default())),
        // Answers trap paths inside a fallback added after the layer.
        "late-fallback" => app.layer(trap()).fallback(|| async { StatusCode::NOT_FOUND }),
        other => panic!("{other}"),
    };
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let client = async {
        match scenario.as_str() {
            "log-own" | "log-mount" => {
                for target in targets() {
                    println!("ANSWER {}", raw(port, &target).await);
                    tokio::time::sleep(Duration::from_millis(30)).await;
                }
            }
            "layers" => {
                raw(port, b"GET / HTTP/1.1\r\nHost: a\r\nUser-Agent: Mozilla/5.0\r\nConnection: close\r\n\r\n").await;
                let mut stream = tokio::net::TcpStream::connect(("127.0.0.1", port)).await.unwrap();
                stream.write_all(b"GET /flood HTTP/1.1\r\nHost: a\r\nUser-Agent: Mozilla/5.0\r\n\r\n").await.unwrap();
                let started = Instant::now();
                tokio::time::sleep(Duration::from_millis(400)).await;
                let open = sse.open_connections();
                while sse.open_connections() != 0 && started.elapsed() < Duration::from_secs(4) {
                    tokio::time::sleep(Duration::from_millis(5)).await;
                }
                println!("ANSWER opened {open}, left {} after {:?}", sse.open_connections(), started.elapsed());
            }
            _ => {
                for path in ["/old-admin", "/.env"] {
                    let request = format!("GET {path} HTTP/1.1\r\nHost: a\r\nUser-Agent: Mozilla/5.0\r\nConnection: close\r\n\r\n");
                    println!("ANSWER {path} {}", raw(port, request.as_bytes()).await);
                }
            }
        }
        stop.send(()).unwrap();
    };
    let server = Server::new(app.into()).run_with_shutdown(port, async {
        let _ = stopped.await;
    });
    let (served, ()) = tokio::join!(server, client);
    served.unwrap();
}

fn run(scenario: &str, env: &[(&str, &str)]) -> String {
    let directory = std::env::temp_dir().join(format!("rv-{scenario}-{}-{}", env.len(), std::process::id()));
    std::fs::create_dir_all(directory.join("static")).unwrap();
    let output = Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "scenario", "--nocapture"])
        .current_dir(&directory)
        .env(KEY, scenario)
        .envs(env.iter().copied())
        .output()
        .unwrap();
    std::fs::remove_dir_all(&directory).unwrap();
    format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr))
}

#[test]
fn review_all() {
    for scenario in ["log-own", "log-mount", "layers", "routed-trap", "other-router", "route-layer", "deep-wildcard", "late-fallback"] {
        for env in [&[][..], &[("RULLST_ACCESS_LOG", "errors")][..]] {
            if !env.is_empty() && !scenario.starts_with("log") { continue; }
            for line in run(scenario, env).lines() {
                if line.contains("ANSWER") || line.contains("[HTTP]") || line.contains("Honeypot") || line.contains("panick") {
                    let shown: String = line.chars().take(170).collect();
                    println!("OBS {scenario} {}: {shown:?}", env.len());
                }
            }
        }
    }
}
