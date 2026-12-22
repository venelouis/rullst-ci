extern crate rullst_core as rullst;
use rullst_macros::memoize;
fn block<F:std::future::Future>(f:F)->F::Output{tokio::runtime::Builder::new_current_thread().build().unwrap().block_on(f)} #[memoize] async fn f(a:i32)->i32{let g=async |x:i32| -std::future::ready(x).await; block(g(a))} #[memoize] async fn h(a:i32)->i32{let g=async |x:i32| -std::future::ready(x).await; g(a).await-1} fn main(){for _ in 0..2{assert_eq!(f(3),-3);assert_eq!(block(h(3)),-4);}}
