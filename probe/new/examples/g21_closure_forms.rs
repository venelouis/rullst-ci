extern crate rullst_core as rullst;
use rullst_macros::memoize;
fn block<F:std::future::Future>(f:F)->F::Output{tokio::runtime::Builder::new_current_thread().build().unwrap().block_on(f)} 
async fn ap<F:AsyncFn(i32)->i32>(f:F,x:i32)->i32{f(x).await}
#[memoize] async fn a(q:i32)->i32{block(ap(async |x:i32| -{std::future::ready(x).await},q))}
#[memoize] async fn b(q:i32)->i32{block(ap(async move |x:i32| -> i32 {-std::future::ready(x).await},q))}
#[memoize] async fn d(q:i32)->i32{block(ap(async |x:i32| if x>0 {-std::future::ready(x).await} else {std::future::ready(x).await},q))}
#[memoize] async fn e(q:i32)->i32{ap(async |x:i32| -std::future::ready(x).await,{std::future::ready(q).await}).await}
#[memoize] async fn g(q:i32)->i32{let _z=(async || -1,2);block(async move{-std::future::ready(q).await})}
#[memoize] async fn h(q:i32)->i32{let v=[async |x:i32| {-std::future::ready(x).await}];block(v[0](q))}
fn main(){for _ in 0..2{assert_eq!(a(3),-3);assert_eq!(b(3),-3);assert_eq!(d(3),-3);assert_eq!(block(e(3)),-3);assert_eq!(g(3),-3);assert_eq!(h(3),-3);}}
