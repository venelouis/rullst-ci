extern crate rullst_core as rullst;
use rullst_macros::memoize_old as memoize;
fn block<F:std::future::Future>(f:F)->F::Output{tokio::runtime::Builder::new_current_thread().build().unwrap().block_on(f)} #[memoize] async fn f(a:u32)->u32{block(async move{std::future::ready(a).await+1})} fn main(){for _ in 0..2{assert_eq!(f(1),2);}}
