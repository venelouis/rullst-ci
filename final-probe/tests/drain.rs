use std::time::{Duration, Instant};
macro_rules! side { ($m:ident, $c:ident) => { mod $m {
    use $c::*; use super::*;
    pub async fn open(url: &str) -> SqliteBroker {
        SqliteBroker::connect(url.to_string(), BrokerConfig::try_new("mix").unwrap().with_limits(500, 8, 3, 4096).unwrap()).await.unwrap()
    }
    pub async fn seed(b: &SqliteBroker) {
        b.subscribe(SubscriptionRequest::try_new("t", "g", StartPosition::Earliest).unwrap()).await.unwrap();
        for i in 0..150 { b.publish(PublishRequest::try_new("t", "k", format!("e/{i}"), b"x".to_vec()).unwrap()).await.unwrap(); }
    }
    pub async fn drain(b: SqliteBroker) -> (usize, u128) {
        let (mut n, mut idle, mut wait) = (0, 0, 0);
        while idle < 5 {
            let t = Instant::now();
            let d = b.receive(ReceiveRequest::try_new("t", "g", stringify!($m), 5, Duration::from_secs(60)).unwrap()).await.unwrap();
            wait = wait.max(t.elapsed().as_millis());
            if d.is_empty() { idle += 1; tokio::time::sleep(Duration::from_millis(20)).await; continue; }
            idle = 0;
            for x in d { b.ack(x.ack_token()).await.unwrap(); n += 1; }
        }
        (n, wait)
    }
} } }
side!(old, msg_old);
side!(new, msg_new);
macro_rules! pair { ($tag:literal, $a:ident, $b:ident) => {{
    let mut out = vec![];
    for _ in 0..10 {
        let dir = tempfile::tempdir().unwrap();
        let url = format!("sqlite://{}", dir.path().join("m.db").display());
        let (a, b) = ($a::open(&url).await, $b::open(&url).await);
        $a::seed(&a).await;
        let (x, y) = tokio::join!(tokio::spawn($a::drain(a)), tokio::spawn($b::drain(b)));
        let (x, y) = (x.unwrap(), y.unwrap());
        assert_eq!(x.0 + y.0, 150);
        out.push(format!("{}/{} (longest receive {}/{} ms)", x.0, y.0, x.1, y.1));
    }
    println!("MIX drain {}: {}", $tag, out.join(", "));
}} }
#[tokio::test(flavor = "multi_thread")]
async fn split() { pair!("old+old", old, old); pair!("new+new", new, new); pair!("old+new", old, new); pair!("new+old", new, old); }
