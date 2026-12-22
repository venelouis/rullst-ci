#![cfg(feature = "orm")]
use rullst::orm as rullst_orm;
use rullst_orm::{Error, Orm, RowSnapshot, dispatch_executor as de, execute_query as eq};
#[derive(Debug, Clone, Orm)]
#[orm(table = "f")]
struct FacadeRow { id: i32, name: String, #[sqlx(skip)] snapshot: RowSnapshot }
async fn both(name: &str) -> Result<u64, Error> {
    let q = rullst_orm::_sqlx::query("SELECT 1");
    let a = eq!(q, execute, pool)?.rows_affected();
    let owned = name.to_string();
    let b = de!(read_pool, |c| { if owned.is_empty() { return Ok(0); } rullst_orm::_sqlx::query("SELECT 1").execute(c).await })?;
    let n = FacadeRow::query().count().await?; FacadeRow::query().pluck_string("name").await?; FacadeRow::query().where_id(1).delete_all().await?;
    Ok(a + b.rows_affected() + n as u64)
}
#[test]
fn compiles() { fn send<T: Send>(_: T) {} send(both("x")); }
