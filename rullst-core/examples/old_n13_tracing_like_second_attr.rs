extern crate rullst_core as rullst;
use rullst_macros::memoize_old as memoize;
#[memoize] #[tokio::main(flavor="current_thread")] async fn f(a:u32)->u32{std::future::ready(a).await+1} fn main(){for _ in 0..2{assert_eq!(f(1),2);}}
