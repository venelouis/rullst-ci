extern crate rullst_core as rullst;
use rullst_macros::memoize;
use rullst_macros::html; #[memoize] async fn f(a:u32)->rullst::html::Markup{html!{<p>Please take {std::future::ready(a).await} now</p>}} #[tokio::main(flavor="current_thread")] async fn main(){for _ in 0..2{assert!(f(1).await.as_str().contains("1"));}}
