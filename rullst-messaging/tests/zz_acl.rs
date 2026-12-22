#![cfg(feature = "redis-streams")]
#[allow(dead_code)] mod redis_support;
use redis_support::*; use rullst_messaging::*;
#[tokio::test]
async fn zz_acl() {
    for (what, deny, allow) in [("read command", "-hget", "+hget"), ("hgetall", "-hgetall", "+hgetall"), ("sismember", "-sismember", "+sismember"), ("smembers", "-smembers", "+smembers"), ("exists", "-exists", "+exists"), ("xadd", "-xadd", "+xadd"), ("time", "-time", "+time")] {
        let ns = unique("acl"); let broker = RedisBroker::provision(configuration(&ns)).await.unwrap();
        broker.subscribe(subscription("orders", "one", StartPosition::Earliest)).await.unwrap();
        let mut c = raw().await;
        let _: () = redis::cmd("ACL").arg("SETUSER").arg("default").arg(deny).query_async(&mut c).await.unwrap();
        let denied = broker.publish(publication("orders", "k1")).await.map(|_| ());
        let _: () = redis::cmd("ACL").arg("SETUSER").arg("default").arg(allow).query_async(&mut c).await.unwrap();
        println!("R deny {what}: {denied:?}; after restoring: {:?}", broker.publish(publication("orders", "k2")).await.map(|_| ()));
    }
    let ns = unique("oom"); let broker = RedisBroker::provision(configuration(&ns)).await.unwrap(); broker.subscribe(subscription("orders", "one", StartPosition::Earliest)).await.unwrap(); let mut c = raw().await;
    let _: () = redis::cmd("CONFIG").arg("SET").arg("maxmemory").arg("1").query_async(&mut c).await.unwrap();
    println!("R OOM {:?}", broker.publish(publication("orders", "k")).await.map(|_| ()));
    let _: () = redis::cmd("CONFIG").arg("SET").arg("maxmemory").arg("0").query_async(&mut c).await.unwrap();
    println!("R after OOM {:?}", broker.publish(publication("orders", "k")).await.map(|_| ()));
}
