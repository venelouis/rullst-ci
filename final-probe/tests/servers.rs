#![allow(clippy::all, dead_code)]
use std::collections::BTreeMap;
use std::future::Future;
use std::time::Duration;

fn name(e: impl std::fmt::Debug) -> String {
    let s = format!("{e:?}");
    if s.starts_with("WebhookReplay") { return "WebhookReplay".into(); }
    s.chars().take(80).collect()
}
fn uid() -> String { uuid::Uuid::new_v4().simple().to_string() }
fn var(k: &str) -> String { std::env::var(k).unwrap() }
fn tally(v: impl IntoIterator<Item = String>) -> BTreeMap<String, usize> {
    let mut m = BTreeMap::new();
    for s in v { *m.entry(s).or_insert(0) += 1; }
    m
}
/// Runs f(side 0) and f(side 1) for every key, both sides at once, 8 tasks each.
async fn race<F, G>(keys: usize, a: F, b: G) -> Vec<(usize, u8, String)>
where
    F: AsyncFnShim, G: AsyncFnShim,
{
    use futures::StreamExt;
    let one = async { futures::stream::iter(0..keys).map(|k| { let f = a.call(k); async move { (k, 0u8, f.await) } }).buffer_unordered(8).collect::<Vec<_>>().await };
    let two = async { futures::stream::iter(0..keys).map(|k| { let f = b.call(k); async move { (k, 1u8, f.await) } }).buffer_unordered(8).collect::<Vec<_>>().await };
    let (mut x, y) = tokio::join!(one, two);
    x.extend(y);
    x
}
trait AsyncFnShim { fn call(&self, k: usize) -> std::pin::Pin<Box<dyn Future<Output = String> + Send + '_>>; }
impl<F> AsyncFnShim for F where F: Fn(usize) -> std::pin::Pin<Box<dyn Future<Output = String> + Send>> {
    fn call(&self, k: usize) -> std::pin::Pin<Box<dyn Future<Output = String> + Send + '_>> { self(k) }
}
fn report(tag: &str, r: &[(usize, u8, String)]) {
    for s in 0..2u8 { println!("MIX {tag} side{s}: {:?}", tally(r.iter().filter(|x| x.1 == s).map(|x| x.2.clone()))); }
}

// ---------------------------------------------------------------- Capital
macro_rules! capital { ($m:ident, $c:ident) => { mod $m {
    use super::name;
    use $c::*;
    use std::time::Duration;
    pub async fn quota(url: &str) -> SqlQuotaStore { let s = SqlQuotaStore::connect(url).await.unwrap(); s.prepare_schema().await.unwrap(); s }
    fn req(sub: &str, key: &str, limit: u64) -> QuotaRequest {
        QuotaRequest::try_new(BillingSubject::try_new("workspace", sub).unwrap(), "f", key, 1, limit).unwrap()
    }
    pub async fn reserve(s: SqlQuotaStore, sub: String, key: String, limit: u64) -> String {
        match s.reserve(&req(&sub, &key, limit)).await {
            Ok(g) => (if g.is_replay() { "replay" } else { "granted" }).into(),
            Err(QuotaError::LimitExceeded { .. }) => "limit".into(),
            Err(e) => name(e),
        }
    }
    pub async fn release(s: SqlQuotaStore, sub: String, key: String, limit: u64) -> String {
        match s.reserve(&req(&sub, &key, limit)).await {
            Ok(g) if g.is_replay() => match s.release(&g).await { Ok(b) => format!("released={b}"), Err(e) => name(e) },
            Ok(_) => "granted-again".into(),
            Err(e) => name(e),
        }
    }
    pub async fn usage(s: &SqlQuotaStore, sub: &str) -> u64 { s.usage(&BillingSubject::try_new("workspace", sub).unwrap(), "f").await.unwrap() }
    pub async fn hooks(url: &str) -> SqlWebhookReplayStore {
        let s = SqlWebhookReplayStore::connect(url, 100_000, Duration::from_secs(3600)).await.unwrap(); s.prepare_schema().await.unwrap(); s
    }
    pub async fn event(s: SqlWebhookReplayStore, key: String) -> String {
        match s.check_and_record_event_key("stripe", &key).await { Ok(()) => "first".into(), Err(e) => name(e) }
    }
    pub async fn payload(s: SqlWebhookReplayStore, key: String) -> String {
        match s.check_and_record_payload("stripe", key.as_bytes()).await { Ok(()) => "first".into(), Err(e) => name(e) }
    }
    /// Claim inside a caller's transaction that stays open, then commits or rolls back.
    pub async fn held(s: SqlWebhookReplayStore, key: String, commit: bool, ready: tokio::sync::oneshot::Sender<()>) -> String {
        let mut tx = s.pool().begin().await.unwrap();
        let r = s.check_and_record_event_key_with_transaction(&mut tx, "stripe", &key).await;
        ready.send(()).unwrap();
        tokio::time::sleep(Duration::from_millis(400)).await;
        if commit { tx.commit().await.unwrap() } else { tx.rollback().await.unwrap() }
        match r { Ok(()) => "first".into(), Err(e) => name(e) }
    }
} } }
capital!(cap_o, cap_old);
capital!(cap_n, cap_new);

macro_rules! capital_pair { ($tag:expr, $a:ident, $b:ident, $url:expr) => {{
    let tag = $tag; let url: &str = $url;
    let (a, b) = ($a::quota(url).await, $b::quota(url).await);
    // the same 150 keys from both, limit 100
    let sub = uid();
    let r = { let (a, b, s1, s2) = (a.clone(), b.clone(), sub.clone(), sub.clone());
        race(150, move |k: usize| Box::pin($a::reserve(a.clone(), s1.clone(), format!("k{k}"), 100)) as _,
                  move |k: usize| Box::pin($b::reserve(b.clone(), s2.clone(), format!("k{k}"), 100)) as _).await };
    report(&format!("quota {tag}"), &r);
    let granted = r.iter().filter(|x| x.2 == "granted").count();
    let (ua, ub) = ($a::usage(&a, &sub).await, $b::usage(&b, &sub).await);
    println!("MIX quota {tag}: granted={granted} usage={ua}/{ub}");
    assert!(granted <= 100 && ua == granted as u64 && ua == ub);
    // both release the same grants: each released exactly once
    let keys: Vec<usize> = r.iter().filter(|x| x.2 == "granted").map(|x| x.0).collect();
    let n = keys.len();
    let r = { let (a, b, s1, s2, k1, k2) = (a.clone(), b.clone(), sub.clone(), sub.clone(), keys.clone(), keys.clone());
        race(n, move |k: usize| Box::pin($a::release(a.clone(), s1.clone(), format!("k{}", k1[k]), 100)) as _,
                move |k: usize| Box::pin($b::release(b.clone(), s2.clone(), format!("k{}", k2[k]), 100)) as _).await };
    report(&format!("quota release {tag}"), &r);
    let left = $b::usage(&b, &sub).await as i64;
    let rel = r.iter().filter(|x| x.2 == "released=true").count() as i64;
    let again = r.iter().filter(|x| x.2 == "granted-again").count() as i64;
    println!("MIX quota release {tag}: left={left} released={rel} granted_again={again}");
    assert_eq!(left, n as i64 + again - rel, "usage must equal grants minus releases");

    let (a, b) = ($a::hooks(url).await, $b::hooks(url).await);
    let run = uid();
    for kind in ["event", "payload"] {
        let r = { let (a, b, s1, s2) = (a.clone(), b.clone(), run.clone(), run.clone());
            race(200, move |k: usize| { let (a, key) = (a.clone(), format!("{s1}-{k}")); if kind == "event" { Box::pin($a::event(a, key)) as _ } else { Box::pin($a::payload(a, key)) as _ } },
                      move |k: usize| { let (b, key) = (b.clone(), format!("{s2}-{k}")); if kind == "event" { Box::pin($b::event(b, key)) as _ } else { Box::pin($b::payload(b, key)) as _ } }).await };
        report(&format!("webhook {kind} {tag}"), &r);
        let mut first = BTreeMap::new();
        for x in r.iter().filter(|x| x.2 == "first") { *first.entry(x.0).or_insert(0) += 1; }
        println!("MIX webhook {kind} {tag}: accepted keys={} of 200, twice={}", first.len(), first.values().filter(|n| **n > 1).count());
        assert!(first.values().all(|n| *n == 1));
    }
    for commit in [true, false] {
        let key = uid();
        let (tx, rx) = tokio::sync::oneshot::channel();
        let h = tokio::spawn($a::held(a.clone(), key.clone(), commit, tx));
        rx.await.unwrap();
        let second = $b::event(b.clone(), key.clone()).await;
        println!("MIX webhook held {tag} commit={commit}: holder={} other={second}", h.await.unwrap());
        assert_eq!(second == "first", !commit);
    }
}} }
#[tokio::test(flavor = "multi_thread")]
async fn capital() {
    for k in ["PG", "MY", "MARIA"] {
        let url = var(k);
        capital_pair!(format!("{k} old+old"), cap_o, cap_o, &url);
        capital_pair!(format!("{k} old+new"), cap_o, cap_n, &url);
        capital_pair!(format!("{k} new+old"), cap_n, cap_o, &url);
        capital_pair!(format!("{k} new+new"), cap_n, cap_n, &url);
    }
}

// ---------------------------------------------------------------- Privacy
macro_rules! privacy { ($m:ident, $c:ident) => { mod $m {
    use super::name;
    use $c::age_assurance::{PostgresReplayStore, ReplayStore};
    use $c::consent::*;
    pub async fn replay(url: &str) -> PostgresReplayStore { PostgresReplayStore::initialize(url.to_string(), 5000).await.unwrap() }
    pub async fn reopen(url: &str) -> String { match PostgresReplayStore::connect(url.to_string(), 5000).await { Ok(_) => "ok".into(), Err(e) => name(e) } }
    pub async fn claim(s: PostgresReplayStore, n: usize) -> String {
        let mut d = [0u8; 32]; d[..8].copy_from_slice(&(n as u64).to_le_bytes());
        match s.claim(d, 1_100, 1_000).await { Ok(true) => "won".into(), Ok(false) => "replay".into(), Err(e) => name(e) }
    }
    pub async fn gate(url: &str) -> std::sync::Arc<ConsentGate<PostgresConsentStore>> {
        std::sync::Arc::new(ConsentGate::new(PostgresConsentStore::initialize(url.to_string(), 5000).await.unwrap()).unwrap())
    }
    fn who(k: usize) -> (ConsentSubject, ConsentPurpose) { (ConsentSubject::new(format!("u{k}"), "t").unwrap(), ConsentPurpose::new("p", "v1").unwrap()) }
    pub async fn grant(g: std::sync::Arc<ConsentGate<PostgresConsentStore>>, k: usize, rev: u64) -> String {
        let (s, p) = who(k);
        let sub = ConsentSubmission::new(p.clone(), rev, ConsentChoice::Granted).unwrap();
        let until = SystemConsentClock.now().unwrap() + 3600;
        match g.choose(&s, &p, &sub, until).await { Ok(r) => format!("rev={}", r.revision()), Err(e) => name(e) }
    }
    pub async fn withdraw(g: std::sync::Arc<ConsentGate<PostgresConsentStore>>, k: usize) -> String {
        let (s, p) = who(k); match g.withdraw(&s, &p).await { Ok(r) => format!("rev={}", r.revision()), Err(e) => name(e) }
    }
    pub async fn allows(g: std::sync::Arc<ConsentGate<PostgresConsentStore>>, k: usize) -> String {
        let (s, p) = who(k); match g.allows(&s, &p).await { Ok(b) => b.to_string(), Err(e) => name(e) }
    }
} } }
privacy!(prv_o, prv_old);
privacy!(prv_n, prv_new);
async fn exec(url: &str, sql: &str) {
    use sqlx::Connection;
    let mut c = sqlx::PgConnection::connect(url).await.unwrap();
    sqlx::raw_sql(sqlx::AssertSqlSafe(sql.to_string())).execute(&mut c).await.unwrap();
}
macro_rules! privacy_pair { ($tag:expr, $a:ident, $b:ident, $url:expr) => {{
    let (tag, url) = ($tag, $url);
    exec(url, "DROP SCHEMA IF EXISTS rullst_consent CASCADE; DROP SCHEMA IF EXISTS rullst_age_replay CASCADE").await;
    let (a, b) = ($a::replay(url).await, $b::replay(url).await);
    let r = { let (a, b) = (a.clone(), b.clone());
        race(300, move |k: usize| Box::pin($a::claim(a.clone(), k)) as _, move |k: usize| Box::pin($b::claim(b.clone(), k)) as _).await };
    report(&format!("replay {tag}"), &r);
    let mut won = BTreeMap::new();
    for x in r.iter().filter(|x| x.2 == "won") { *won.entry(x.0).or_insert(0) += 1; }
    assert!(won.len() == 300 && won.values().all(|n| *n == 1));
    let (a, b) = ($a::gate(url).await, $b::gate(url).await);
    let r = { let (a, b) = (a.clone(), b.clone());
        race(200, move |k: usize| Box::pin($a::grant(a.clone(), k, 0)) as _, move |k: usize| Box::pin($b::grant(b.clone(), k, 0)) as _).await };
    report(&format!("consent grant rev0 {tag}"), &r);
    assert_eq!(r.iter().filter(|x| x.2 == "rev=1").count(), 200);
    let mut bad = 0;
    for k in 0..40 {
        assert_eq!($b::allows(b.clone(), k).await, "true");
        let w = $a::withdraw(a.clone(), k).await; if w != "rev=2" { println!("MIX withdraw {tag} {w}"); bad += 1; }
        assert_eq!($b::allows(b.clone(), k).await, "false");
        let g = $b::grant(b.clone(), k, 2).await; if g != "rev=3" { println!("MIX regrant {tag} {g}"); bad += 1; }
        assert_eq!($a::allows(a.clone(), k).await, "true");
    }
    assert_eq!(bad, 0);
    // withdraw against a stale grant: whatever order, the later state is consistent for both
    let r = { let (a, b) = (a.clone(), b.clone());
        race(40, move |k: usize| Box::pin($a::withdraw(a.clone(), k)) as _, move |k: usize| Box::pin($b::grant(b.clone(), k, 3)) as _).await };
    report(&format!("consent withdraw|grant {tag}"), &r);
    for k in 0..40 { let (x, y) = ($a::allows(a.clone(), k).await, $b::allows(b.clone(), k).await); assert_eq!((x.as_str(), y.as_str()), ("false", "false"), "{k}"); }
}} }
#[tokio::test(flavor = "multi_thread")]
async fn privacy() {
    let url = &var("PGP");
    privacy_pair!("old+old", prv_o, prv_o, url);
    privacy_pair!("new+new", prv_n, prv_n, url);
    privacy_pair!("new+old", prv_n, prv_o, url);
    privacy_pair!("old+new", prv_o, prv_n, url);
    // migration to version 2 while an old process claims
    let (o, n) = (prv_o::replay(url).await, prv_n::replay(url).await);
    let oc = o.clone();
    let t = tokio::spawn(async move { let mut v = vec![]; for k in 1000..1400 { v.push(prv_o::claim(oc.clone(), k).await); } v });
    tokio::time::sleep(Duration::from_millis(150)).await;
    n.prepare_subject_limit().await.unwrap();
    println!("MIX replay old while prepare_subject_limit runs: {:?}", tally(t.await.unwrap()));
    println!("MIX replay after v2: old reopen={} new reopen={} new(no limit) known nonce={} fresh={}", prv_o::reopen(url).await, prv_n::reopen(url).await, prv_n::claim(n.clone(), 1000).await, prv_n::claim(n.clone(), 9000).await);
}

// ---------------------------------------------------------------- Redis
macro_rules! redis { ($m:ident, $c:ident) => { mod $m {
    use super::{name, var};
    use $c::*;
    use std::time::Duration;
    pub async fn open(ns: &str, provision: bool) -> RedisBroker {
        let c = BrokerConfig::try_new(ns).unwrap().with_limits(2000, 8, 3, 4096).unwrap();
        let c = RedisBrokerConfig::try_new(c, "gen", var("REDIS"), "default", var("REDIS_PW")).unwrap().allow_loopback_for_tests().unwrap();
        if provision { RedisBroker::provision(c).await.unwrap() } else { RedisBroker::connect(c).await.unwrap() }
    }
    pub async fn sub(b: &RedisBroker, g: &str) -> bool { b.subscribe(SubscriptionRequest::try_new("t", g, StartPosition::Earliest).unwrap()).await.unwrap().was_created() }
    pub async fn publish(b: RedisBroker, key: String) -> String {
        match b.publish(PublishRequest::try_new("t", "k", key, b"x".to_vec()).unwrap()).await { Ok(_) => "ok".into(), Err(e) => name(e) }
    }
    pub async fn take(b: &RedisBroker, g: &str, n: usize, lease: Duration) -> Vec<Delivery> {
        b.receive(ReceiveRequest::try_new("t", g, stringify!($m), n, lease).unwrap()).await.unwrap()
    }
    pub async fn ack(b: &RedisBroker, d: &Delivery) -> String { match b.ack(d.ack_token()).await { Ok(()) => "ok".into(), Err(e) => name(e) } }
    pub async fn retry(b: &RedisBroker, d: &Delivery) -> String { match b.retry(d.ack_token(), Duration::ZERO, FailureCode::try_new("x.y").unwrap()).await { Ok(r) => name(r).split(' ').next().unwrap().into(), Err(e) => name(e) } }
    pub async fn dead(b: &RedisBroker, g: &str) -> usize { b.dead_letters(DeadLetterQuery::try_new("t", g, 50).unwrap()).await.unwrap().len() }
    pub async fn purge(b: &RedisBroker) -> usize { b.purge_terminal(PurgeRequest::try_new("t", 100).unwrap()).await.unwrap().removed() }
    pub fn id(d: &Delivery) -> String { format!("{:?}", d.envelope().id()) }
    pub async fn drain(b: RedisBroker, g: &'static str) -> (Vec<String>, Vec<String>) {
        let (mut ids, mut errs, mut idle) = (vec![], vec![], 0);
        while idle < 10 {
            match b.receive(ReceiveRequest::try_new("t", g, stringify!($m), 5, Duration::from_secs(60)).unwrap()).await {
                Ok(d) if d.is_empty() => { idle += 1; tokio::time::sleep(Duration::from_millis(20)).await; }
                Ok(d) => { idle = 0; for x in d { match b.ack(x.ack_token()).await { Ok(()) => ids.push(id(&x)), Err(e) => errs.push(name(e)) } } }
                Err(e) => { idle += 1; errs.push(name(e)); }
            }
        }
        (ids, errs)
    }
} } }
redis!(red_o, msg_old);
redis!(red_n, msg_new);
macro_rules! redis_pair { ($tag:expr, $a:ident, $b:ident) => {{
    let tag = $tag; let ns = format!("n{}", uid());
    let a = $a::open(&ns, true).await; let b = $b::open(&ns, false).await;
    assert!($a::sub(&a, "g").await); assert!(!$b::sub(&b, "g").await); $b::sub(&b, "h").await;
    let r = { let (a, b) = (a.clone(), b.clone());
        race(300, move |k: usize| Box::pin($a::publish(a.clone(), format!("k{k}"))) as _, move |k: usize| Box::pin($b::publish(b.clone(), format!("k{k}"))) as _).await };
    report(&format!("redis publish {tag}"), &r);
    let (x, y, z, w) = tokio::join!(tokio::spawn($a::drain(a.clone(), "g")), tokio::spawn($b::drain(b.clone(), "g")), tokio::spawn($a::drain(a.clone(), "g")), tokio::spawn($b::drain(b.clone(), "g")));
    let parts = [x.unwrap(), y.unwrap(), z.unwrap(), w.unwrap()];
    println!("MIX redis drain {tag}: per worker {:?} errors {:?}", parts.iter().map(|p| p.0.len()).collect::<Vec<_>>(), tally(parts.iter().flat_map(|p| p.1.clone())));
    let mut ids: Vec<String> = parts.iter().flat_map(|p| p.0.clone()).collect(); let n = ids.len(); ids.sort(); ids.dedup();
    assert_eq!((n, ids.len()), (300, 300));
    // leases: b takes over after a's lease ends; a's late ack is refused; b's counts
    let d = $a::take(&a, "h", 3, Duration::from_secs(1)).await; assert_eq!(d.len(), 3);
    tokio::time::sleep(Duration::from_millis(1300)).await;
    // the other 297 messages come first: take and settle them until the three return
    let di = d.iter().map($a::id).collect::<Vec<_>>();
    let (mut e, mut others) = (vec![], 0);
    for _ in 0..12 {
        for x in $b::take(&b, "h", 100, Duration::from_secs(60)).await {
            if di.contains(&$b::id(&x)) { e.push(x) } else { assert_eq!($b::ack(&b, &x).await, "ok"); others += 1; }
        }
    }
    println!("MIX redis redelivery {tag}: {} of 3 expired leases came back, {others} others", e.len());
    assert_eq!((e.len(), others), (3, 297));
    let da = di.iter().position(|x| *x == $b::id(&e[0])).unwrap();
    let (at, rest) = (0, [1, 2]);
    println!("MIX redis lease {tag}: late ack={} owner ack={}", $a::ack(&a, &d[da]).await, $b::ack(&b, &e[at]).await);
    // retry by b, last attempt by a, dead letters seen by both
    let r1 = $b::retry(&b, &e[rest[0]]).await;
    let f = $a::take(&a, "h", 1, Duration::from_secs(30)).await;
    println!("MIX redis next after retry {tag}: got {} same={}", f.len(), $a::id(&f[0]) == $b::id(&e[rest[0]]));
    let r2 = $a::retry(&a, &f[0]).await;
    println!("MIX redis retry {tag}: {r1} then {r2}; dead {}/{}", $a::dead(&a, "h").await, $b::dead(&b, "h").await);
    assert_eq!($a::dead(&a, "h").await, $b::dead(&b, "h").await);
    $b::ack(&b, &e[rest[1]]).await;
    let _ = $a::drain(a.clone(), "h").await;
    let (p, q) = ($a::purge(&a).await, $b::purge(&b).await);
    println!("MIX redis purge {tag}: {p} then {q}");
    (ns, a, b)
}} }
#[tokio::test(flavor = "multi_thread")]
async fn redis() {
    let _ = redis_pair!("old+old", red_o, red_o);
    let _ = redis_pair!("new+new", red_n, red_n);
    for _ in 0..3 { let _ = redis_pair!("new+old", red_n, red_o); }
    let (_, o, n) = redis_pair!("old+new", red_o, red_n);
    // the new process retires a group that an old consumer still reads
    red_n::publish(n.clone(), "late".into()).await;
    let held = red_o::take(&o, "h", 1, Duration::from_secs(30)).await;
    use msg_new::MessageAdmin as _;
    let r = n.retire_group(msg_new::RetireGroupRequest::try_new("t", "h").unwrap()).await.unwrap();
    let recv = { use msg_old::MessageBroker as _; match o.receive(msg_old::ReceiveRequest::try_new("t", "h", "c", 1, Duration::from_secs(5)).unwrap()).await { Ok(d) => format!("ok {}", d.len()), Err(e) => name(e) } };
    println!("MIX redis retire: retired={} unfinished={} old late ack={} old receive={recv}", r.was_retired(), r.unfinished(), red_o::ack(&o, &held[0]).await);
    let g = red_o::drain(o.clone(), "g").await;
    println!("MIX redis after retire: old drains g {:?}; purge {} publish {}", (g.0.len(), g.1), red_o::purge(&o).await, red_o::publish(o.clone(), "after".into()).await);
}

// ---------------------------------------------------------------- Outbox
macro_rules! outbox { ($m:ident, $c:ident) => { mod $m {
    use super::name;
    use $c::{Orm, outbox::Outbox};
    use std::time::Duration;
    pub async fn init(url: &str) { Orm::init(url).await.unwrap(); }
    pub async fn install() -> String { match Outbox::install().await { Ok(()) => "ok".into(), Err(e) => name(e) } }
    pub async fn enqueue(s: String, k: usize) -> String {
        for n in 0..50 {
            let s = s.clone();
            let r: Result<bool, $c::Error> = Orm::transaction(|_| Box::pin(async move { Ok(Outbox::enqueue(s, format!("e{k}"), "k", &serde_json::json!({"a":1,"b":k})).await?.inserted) })).await;
            match r { Ok(b) => return format!("inserted={b}"), Err(e) if n == 49 => return name(e), Err(_) => tokio::time::sleep(Duration::from_millis(10)).await }
        }
        unreachable!()
    }
    pub async fn claim(s: &str, lease: i64, max: i32) -> Result<Option<(i64, String, i32)>, String> {
        Outbox::claim_next(s, "w", lease, max).await.map(|o| o.map(|e| (e.id, e.claim_key.clone(), e.attempts))).map_err(name)
    }
    pub async fn ack(id: i64, key: &str) -> String { match Outbox::acknowledge(id, key).await { Ok(b) => b.to_string(), Err(e) => name(e) } }
    pub async fn fail(id: i64, key: &str, max: i32) -> String { match Outbox::fail(id, key, "e", max, 0).await { Ok(b) => b.to_string(), Err(e) => name(e) } }
    pub async fn work(s: String) -> (Vec<i64>, Vec<String>) {
        let (mut ids, mut errs, mut idle) = (vec![], vec![], 0);
        while idle < 15 {
            match claim(&s, 120, 100).await {
                Ok(None) => { idle += 1; tokio::time::sleep(Duration::from_millis(20)).await }
                Ok(Some((id, key, _))) => { idle = 0; loop { let r = ack(id, &key).await; match r.as_str() { "true" => { ids.push(id); break } "false" => { errs.push("ack=false".into()); break } _ => { errs.push(format!("ack {r}")); tokio::time::sleep(Duration::from_millis(5)).await } } } }
                Err(e) => { errs.push(format!("claim {e}")); tokio::time::sleep(Duration::from_millis(5)).await }
            }
        }
        (ids, errs)
    }
} } }
outbox!(out_o, orm_old);
outbox!(out_n, rullst_orm);
macro_rules! outbox_pair { ($tag:expr, $a:ident, $b:ident, $during:expr) => {{
    let tag = $tag; let s = format!("s{}", uid());
    let r = { let (s1, s2) = (s.clone(), s.clone());
        race(400, move |k: usize| Box::pin($a::enqueue(s1.clone(), k)) as _, move |k: usize| Box::pin($b::enqueue(s2.clone(), k)) as _).await };
    report(&format!("outbox enqueue {tag}"), &r);
    let ins = r.iter().filter(|x| x.2 == "inserted=true").count();
    assert_eq!(ins, 400);
    let t: Vec<_> = (0..4).flat_map(|_| [tokio::spawn($a::work(s.clone())), tokio::spawn($b::work(s.clone()))]).collect();
    if $during { tokio::time::sleep(Duration::from_millis(100)).await; println!("MIX outbox {tag}: new install() during the drain: {}", out_n::install().await); }
    let mut p = vec![]; for h in t { p.push(h.await.unwrap()); }
    println!("MIX outbox drain {tag}: side0 {} side1 {}; errors side0 {:?} side1 {:?}",
        p.iter().step_by(2).map(|x| x.0.len()).sum::<usize>(), p.iter().skip(1).step_by(2).map(|x| x.0.len()).sum::<usize>(),
        tally(p.iter().step_by(2).flat_map(|x| x.1.clone())), tally(p.iter().skip(1).step_by(2).flat_map(|x| x.1.clone())));
    let mut ids: Vec<i64> = p.iter().flat_map(|x| x.0.clone()).collect(); let n = ids.len(); ids.sort(); ids.dedup();
    assert_eq!((n, ids.len()), (400, 400), "{tag}");
    // leases across
    let s = format!("s{}", uid()); $a::enqueue(s.clone(), 1).await;
    let (id, k1, n1) = $a::claim(&s, 1, 3).await.unwrap().unwrap();
    assert!($b::claim(&s, 1, 3).await.unwrap().is_none());
    tokio::time::sleep(Duration::from_millis(2300)).await;
    let (id2, k2, n2) = $b::claim(&s, 60, 3).await.unwrap().unwrap();
    let (late, failed) = ($a::ack(id, &k1).await, $b::fail(id2, &k2, 3).await);
    let (id3, k3, n3) = $a::claim(&s, 60, 3).await.unwrap().unwrap();
    let last = $a::fail(id3, &k3, 3).await;
    println!("MIX outbox lease {tag}: attempts {n1},{n2},{n3}; late ack={late} fail={failed} last fail={last}; then {:?}", $b::claim(&s, 60, 3).await);
    assert!(id == id2 && id2 == id3 && late == "false" && (n1, n2, n3) == (1, 2, 3) && $b::claim(&s, 60, 3).await.unwrap().is_none());
}} }
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn outbox() {
    let url = var("ORM_URL");
    out_o::init(&url).await; out_n::init(&url).await;
    println!("MIX outbox old install: {}", out_o::install().await);
    outbox_pair!("old+old, old schema", out_o, out_o, false);
    outbox_pair!("new+old, old schema", out_n, out_o, false);
    outbox_pair!("new+old, upgrade", out_n, out_o, true);
    println!("MIX outbox old install after new: {}", out_o::install().await);
    for _ in 0..3 { outbox_pair!("old+new, new schema", out_o, out_n, false); }
    outbox_pair!("new+new", out_n, out_n, false);
}
