extern crate rullst_core as rullst;
use rullst_macros::memoize;
use rullst_macros::html; use rullst::html::Markup; #[memoize] async fn f(a:u32)->Markup{html!{<p>An async use of await-free text {a}</p>}} #[memoize] fn g(a:u32)->Markup{html!{<p>Please await {a}</p>}} fn main(){for _ in 0..2{assert!(g(3).as_str().contains("3"));let _=f(3);}}
