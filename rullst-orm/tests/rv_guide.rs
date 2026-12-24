//! The guide's step on a table made without the index.
use rullst_orm::Orm;
use rullst_orm::schema::Schema;
#[tokio::test]
async fn guide() {
    Orm::init(&std::env::var("RV_URL").unwrap()).await.unwrap();
    Schema::create("chat_messages", |t| {
        t.id(); t.integer("session_id").not_null();
        t.enum_col("role", vec!["system", "user", "assistant"]).not_null();
        t.string("content").not_null(); t.big_integer("created_at").not_null();
    }).await.unwrap();
    Schema::table("chat_messages", |t| { t.index(&["session_id", "id"]); }).await.unwrap();
    println!("GUIDE ok");
}
