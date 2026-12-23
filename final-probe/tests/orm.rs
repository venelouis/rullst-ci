use rullst_orm::{Error, Orm};
use std::future::Future;

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize, rullst_orm::Orm)]
#[orm(table = "items")]
pub struct Item { pub id: i32, pub name: String, pub qty: i32, #[sqlx(skip)] #[serde(skip)] pub snapshot: rullst_orm::RowSnapshot }

fn item(name: &str) -> Item { Item { name: name.into(), ..Default::default() } }
async fn names() -> Vec<String> {
    sqlx::query_scalar("SELECT name || ':' || qty FROM items ORDER BY id").fetch_all(Orm::pool().unwrap()).await.unwrap()
}

#[tokio::test]
async fn combinations() {
    let dir = tempfile::tempdir().unwrap();
    let url = format!("sqlite://{}?mode=rwc", dir.path().join("o.db").display());
    Orm::init(&url).await.unwrap();
    sqlx::query("CREATE TABLE items (id INTEGER PRIMARY KEY AUTOINCREMENT, name TEXT NOT NULL UNIQUE, qty INTEGER NOT NULL)")
        .execute(Orm::pool().unwrap()).await.unwrap();
    for single in [false, true] { for strict in [false, true] {
        let tag = format!("single={single} strict={strict}");
        Orm::set_single_statement_save(single);
        Orm::set_strict_transactions(strict);
        sqlx::query("DELETE FROM items").execute(Orm::pool().unwrap()).await.unwrap();

        // direct failure ignored, nested failure, then more work: SQLite keeps the rest
        Orm::transaction(|_| Box::pin(async {
            let mut a = item("a"); a.save().await?;
            assert!(item("a").save().await.is_err());
            let r: Result<(), Error> = Orm::transaction(|_| Box::pin(async {
                item("lost").save().await?; item("a").save().await?; Ok(())
            })).await;
            assert!(r.is_err());
            a.qty = 5; a.save().await?;
            item("b").save().await?;
            Ok::<_, Error>(())
        })).await.unwrap();
        assert_eq!(names().await, ["a:5", "b:0"], "{tag}");

        // closure error rolls everything back
        let r: Result<(), Error> = Orm::transaction(|_| Box::pin(async {
            item("c").save().await?; Err(Error::Validation("no".into()))
        })).await;
        assert!(r.is_err());
        assert_eq!(names().await, ["a:5", "b:0"], "{tag}");

        // cancelled at many points: never a partial pair, never a stuck pool
        let mut cancelled = 0;
        for polls in 0..60usize {
            let n = format!("x{polls}");
            let mut f = Box::pin(Orm::transaction(|_| Box::pin(async move {
                item(&n).save().await?; item(&format!("{n}-2")).save().await?; Ok::<_, Error>(())
            })));
            let mut left = polls;
            let done = std::future::poll_fn(|cx| {
                if left == 0 { return std::task::Poll::Ready(false); }
                left -= 1;
                f.as_mut().poll(cx).map(|r| { r.unwrap(); true })
            }).await;
            drop(f);
            if !done { cancelled += 1; }
        }
        item("after").save().await.unwrap();
        let all = names().await;
        let ones = all.iter().filter(|x| x.starts_with('x') && !x.contains("-2")).count();
        let twos = all.iter().filter(|x| x.contains("-2")).count();
        println!("MIX orm {tag}: cancelled pairs committed {ones}/{twos} cancelled={cancelled} of 60");
        assert_eq!(ones, twos, "{tag}");
        assert_eq!(all.last().unwrap(), "after:0");
    }}
}
