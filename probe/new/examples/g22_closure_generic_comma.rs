extern crate rullst_core as rullst;
use rullst_macros::memoize;
fn block<F:std::future::Future>(f:F)->F::Output{tokio::runtime::Builder::new_current_thread().build().unwrap().block_on(f)} async fn two<A,B>(x:i32)->i32{x} #[memoize] async fn f(q:i32)->i32{let g=async |x:i32| two::<u8,u8>(x).await; block(g(q))} fn main(){for _ in 0..2{assert_eq!(f(3),3);}}
