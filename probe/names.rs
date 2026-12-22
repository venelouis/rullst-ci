#![cfg(feature = "strict-sqlite")]
#![allow(unused_imports, dead_code)]
use rullst_orm::*;
use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Default, Serialize, Deserialize, Orm)]
#[orm(table = "articles", full_row_save)]
struct Article { id: i32, body: String }
trait Ext: Sized {
    fn save_to_redis(&self) -> u8 { 1 }
    fn get_from_redis(_id: i32) -> u8 { 2 }
    fn increment_redis_field(_id: i32, _f: &str, _a: i64) -> u8 { 3 }
    fn save_with_embedding(&mut self, _c: &u8) -> u8 { 4 }
    fn remember(self, _s: usize) -> u8 { 5 }
}
impl<T> Ext for T {}
#[::core::prelude::v1::test]
fn names() {
    let mut a = Article::default();
    #[cfg(not(feature = "redis"))]
    {
        assert_eq!(a.save_to_redis(), 1);
        assert_eq!(Article::get_from_redis(1), 2);
        assert_eq!(Article::increment_redis_field(1, "x", 1), 3);
        assert_eq!(Article::query().remember(1), 5);
    }
    assert_eq!(a.save_with_embedding(&1), 4);
    assert_eq!(a.remember(1), 5);
    println!("NAMES ok redis={}", cfg!(feature = "redis"));
}
