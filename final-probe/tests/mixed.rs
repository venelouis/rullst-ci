use std::time::Duration;

macro_rules! side {
    ($m:ident, $c:ident) => {
        mod $m {
            use $c::*;
            use std::time::Duration;
            pub async fn open(url: &str) -> SqliteBroker {
                let c = BrokerConfig::try_new("mix").unwrap().with_limits(500, 8, 3, 4096).unwrap();
                SqliteBroker::connect(url.to_string(), c).await.unwrap()
            }
            pub async fn sub(b: &SqliteBroker, g: &str) {
                b.subscribe(SubscriptionRequest::try_new("t", g, StartPosition::Earliest).unwrap()).await.unwrap();
            }
            pub async fn publish(b: &SqliteBroker, from: usize, n: usize) {
                for i in from..from + n {
                    b.publish(PublishRequest::try_new("t", "k", format!("e/{i}"), b"x".to_vec()).unwrap()).await.unwrap();
                }
            }
            pub async fn drain(b: SqliteBroker) -> Vec<String> {
                let mut out = vec![];
                let mut idle = 0;
                while idle < 5 {
                    let d = b.receive(ReceiveRequest::try_new("t", "g", stringify!($m), 5, Duration::from_secs(60)).unwrap()).await.unwrap();
                    if d.is_empty() { idle += 1; tokio::time::sleep(Duration::from_millis(20)).await; continue; }
                    idle = 0;
                    for x in d {
                        b.ack(x.ack_token()).await.unwrap();
                        out.push(format!("{:?}", x.envelope().id()));
                    }
                }
                out
            }
            pub async fn take(b: &SqliteBroker) -> Vec<String> {
                let mut out = vec![];
                for x in b.receive(ReceiveRequest::try_new("t", "g", stringify!($m), 5, Duration::from_secs(60)).unwrap()).await.unwrap() {
                    b.ack(x.ack_token()).await.unwrap();
                    out.push(format!("{:?}", x.envelope().id()));
                }
                out
            }
            pub async fn purge(b: &SqliteBroker) -> usize {
                b.purge_terminal(PurgeRequest::try_new("t", 500).unwrap()).await.unwrap().removed()
            }
        }
    };
}
side!(old, msg_old);
side!(new, msg_new);

#[tokio::test(flavor = "multi_thread")]
async fn messaging_13_0_and_new_share_a_file() {
    let dir = tempfile::tempdir().unwrap();
    let url = format!("sqlite://{}", dir.path().join("m.db").display());
    let o = old::open(&url).await;
    old::sub(&o, "g").await;
    old::publish(&o, 0, 50).await;
    let n = new::open(&url).await;
    tokio::join!(old::publish(&o, 50, 50), new::publish(&n, 100, 50));
    // same keys again, across versions: replays, not new messages
    new::publish(&n, 0, 20).await;
    old::publish(&o, 100, 20).await;
    let (mut early, mut by_old) = (vec![], 0);
    for _ in 0..8 {
        let x = old::take(&o).await;
        by_old += x.len();
        early.extend(x);
        early.extend(new::take(&n).await);
    }
    println!("MIX messaging alternating: old={by_old} both={}", early.len());
    assert_eq!((by_old, early.len()), (40, 80));
    let (a, b) = tokio::join!(tokio::spawn(old::drain(o.clone())), tokio::spawn(new::drain(n.clone())));
    let (a, b) = (a.unwrap(), b.unwrap());
    println!("MIX messaging old={} new={}", a.len(), b.len());
    let mut all = [a, b, early].concat();
    let total = all.len();
    all.sort();
    all.dedup();
    assert_eq!((total, all.len()), (150, 150));
    // a group left over: retired by the new process while the old one lives
    old::sub(&o, "gone").await;
    assert_eq!(new::purge(&n).await, 0);
    use msg_new::MessageAdmin;
    let r = n.retire_group(msg_new::RetireGroupRequest::try_new("t", "gone").unwrap()).await.unwrap();
    assert!(r.was_retired());
    assert_eq!(old::purge(&o).await, 150);
    old::publish(&o, 500, 1).await;
    assert_eq!(new::drain(n.clone()).await.len(), 1);
}

#[tokio::test(flavor = "multi_thread")]
async fn privacy_replay_13_0_and_new_share_a_file() {
    use prv_new::age_assurance::{ReplayStore as N, SqliteReplayStore as New, SubjectLimit};
    use prv_old::age_assurance::{ReplayStore as O, SqliteReplayStore as Old};
    let dir = tempfile::tempdir().unwrap();
    let p = dir.path().join("a.db");
    let o = Old::open(&p, 1000).await.unwrap();
    let n = New::open(&p, 1000).await.unwrap();
    for i in 0..40u8 {
        let (a, b) = tokio::join!(O::claim(&o, [i; 32], 1_100, 1_000), N::claim(&n, [i; 32], 1_100, 1_000));
        assert!(a.unwrap() ^ b.unwrap(), "exactly one version may use nonce {i}");
    }
    let limited = n.clone().with_subject_limit(SubjectLimit::new(3, [7; 32]).unwrap()).await.unwrap();
    // claims kept, both new handles still refuse them; the old process fails closed
    assert!(!N::claim(&n, [1; 32], 1_100, 1_000).await.unwrap());
    assert!(!N::claim(&limited, [2; 32], 1_100, 1_000).await.unwrap());
    let old = O::claim(&o, [99; 32], 1_100, 1_000).await;
    println!("MIX privacy old after v2: {old:?}");
    assert!(old.is_err());
    assert!(Old::open(&p, 1000).await.is_err());
}

#[tokio::test]
async fn sleep_is_linked() { tokio::time::sleep(Duration::from_millis(1)).await; }
