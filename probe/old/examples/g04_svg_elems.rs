extern crate rullst_core as rullst;
use rullst_macros::memoize;
use rullst_macros::html; use rullst::html::Markup; #[memoize] fn f((a,b):(String,u32))->Markup{html!{<svg><use href={a}/></svg>}} #[memoize] async fn g(a:u32)->Markup{html!{<div>@if a>0 {<p>use {std::future::ready(a).await}</p>} else {<p>no</p>}</div>}} #[tokio::main(flavor="current_thread")] async fn main(){for _ in 0..2{assert!(f(("x".into(),1)).as_str().contains("x"));assert!(g(5).await.as_str().contains("5"));}}
