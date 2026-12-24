// Throwaway: what start-up prints for a Rullst.toml with stray keys, and
// what an upgraded connection of the default server can be cast back to.
#![allow(clippy::unwrap_used, clippy::expect_used)]
use axum::routing::get;
use rullst_core::server::Server;
use std::process::Command;
use std::time::Duration;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

async fn upgrade(mut request: axum::extract::Request) -> axum::response::Response {
    let pending = hyper::upgrade::on(&mut request);
    tokio::spawn(async move {
        let upgraded = pending.await.unwrap();
        let plain = hyper_util::server::conn::auto::upgrade::downcast::<hyper_util::rt::TokioIo<tokio::net::TcpStream>>(upgraded).is_ok();
        println!("OBS upgraded connection is a TokioIo<TcpStream>: {plain}");
    });
    axum::response::Response::builder().status(101).header("connection", "upgrade").header("upgrade", "raw").body(axum::body::Body::empty()).unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn scenario() {
    if std::env::var("REVIEW_START").is_err() { return; }
    let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let client = async {
        let mut stream = loop {
            match tokio::net::TcpStream::connect(("127.0.0.1", port)).await { Ok(s) => break s, Err(_) => tokio::time::sleep(Duration::from_millis(20)).await }
        };
        stream.write_all(b"GET /up HTTP/1.1\r\nHost: a\r\nUser-Agent: Mozilla/5.0\r\nConnection: upgrade\r\nUpgrade: raw\r\n\r\n").await.unwrap();
        let mut head = [0_u8; 256];
        let n = stream.read(&mut head).await.unwrap();
        println!("OBS {:?}", String::from_utf8_lossy(&head[..n]).lines().next());
        tokio::time::sleep(Duration::from_millis(300)).await;
        stop.send(()).unwrap();
    };
    let app = axum::Router::new().route("/up", get(upgrade));
    let server = Server::new(app.into()).run_with_shutdown(port, async { let _ = stopped.await; });
    let (served, ()) = tokio::join!(server, client);
    println!("OBS served {served:?}");
}

#[test]
fn review() {
    let directory = std::env::temp_dir().join(format!("rv3-{}", std::process::id()));
    std::fs::create_dir_all(directory.join("static")).unwrap();
    std::fs::write(directory.join("Rullst.toml"), "[database]\nurll = \"postgres://u:DBSECRET@h/d\"\nsqlite_journal_mode = \"wal\"\n[security]\ntoken = \"KEYSECRET\"\ncsp = \"default-src 'self'\"\n[security.waf_body_exempt_fields]\n\"/p\" = [\"bio\"]\n[server]\nwhat = 1\n[application]\nx = 1\n").unwrap();
    let output = Command::new(std::env::current_exe().unwrap()).args(["--exact", "scenario", "--nocapture"]).current_dir(&directory).env("REVIEW_START", "1").output().unwrap();
    std::fs::remove_dir_all(&directory).unwrap();
    let text = format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr));
    for line in text.lines().filter(|l| l.contains("OBS") || l.contains("Rullst.toml") || l.contains("panick")) { println!("OBS {line:?}"); }
    println!("OBS a value printed: {}", text.contains("SECRET"));
}
