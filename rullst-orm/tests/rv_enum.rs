use rullst_orm::Orm;
use rullst_orm::schema::Schema;
#[tokio::test]
async fn enum_not_null() {
    let url = std::env::var("RV_URL").unwrap();
    Orm::init(&url).await.unwrap();
    let made = Schema::create("chat_messages", |table| {
        table.id();
        table.integer("session_id").not_null();
        table.enum_col("role", vec!["system", "user", "assistant"]).not_null();
        table.string("content").not_null();
        table.big_integer("created_at").not_null();
        if std::env::var("RV_INDEX").is_ok() { table.index(&["session_id", "id"]); }
    })
    .await;
    println!("RESULT {url} {made:?}");
}
