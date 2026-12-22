extern crate rullst_core as rullst;
use rullst_macros::memoize;
use rullst_macros::html; use rullst::html::Markup; fn block<F:std::future::Future>(f:F)->F::Output{tokio::runtime::Builder::new_current_thread().build().unwrap().block_on(f)} #[memoize] async fn f(a:u32)->Markup{html!{<p>{block((async |x:u32| std::future::ready(x).await)(a))}</p>}} fn main(){for _ in 0..2{assert!(f(3).as_str().contains("3"));}}
