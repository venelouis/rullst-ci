//! Review probe: a reservation over the limit in the caller's own transaction,
//! which the caller then commits. What stays, and what does the retry get?
use rullst_capital::*;
use rullst_orm::sqlx::{self, Row};
fn request(key: &str, units: u64, limit: u64) -> QuotaRequest { QuotaRequest::try_new(BillingSubject::try_new("workspace", "a").unwrap(), "seats", key, units, limit).unwrap() }
#[tokio::main]
async fn main() {
    let store = SqlQuotaStore::connect(std::env::var("URL").unwrap()).await.unwrap(); store.prepare_schema().await.unwrap();
    for t in ["claims", "counters"] { sqlx::query(sqlx::AssertSqlSafe(format!("DELETE FROM rullst_capital_quota_{t}"))).execute(store.pool()).await.unwrap(); }
    let first = store.reserve(&request("first", 8, 10)).await.unwrap();
    let mut tx = store.begin().await.unwrap();
    let refused = store.reserve_with_transaction(&mut tx, &request("second", 5, 10)).await.map(|_| ()); tx.commit().await.unwrap();
    let claims: i64 = sqlx::query("SELECT COUNT(*) AS n FROM rullst_capital_quota_claims").fetch_one(store.pool()).await.unwrap().get("n");
    println!("  refused {refused:?}; claims after the commit {claims} (1 is right)");
    let mut tx = store.begin().await.unwrap();
    let above = store.reserve_with_transaction(&mut tx, &request("third", 11, 10)).await.map(|_| ()); tx.commit().await.unwrap();
    let claims: i64 = sqlx::query("SELECT COUNT(*) AS n FROM rullst_capital_quota_claims").fetch_one(store.pool()).await.unwrap().get("n");
    println!("  above the whole limit {above:?}; claims {claims} (1 is right); again with room: {:?}", store.reserve(&request("third", 1, 10)).await.map(|g| (g.is_replay(), g.request().units())));
    println!("  first released {:?}; the same request again: {:?}", store.release(&first).await, store.reserve(&request("second", 5, 10)).await.map(|g| (g.is_replay(), g.request().units())));
}
