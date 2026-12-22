extern crate rullst_core as rullst;
use rullst_macros::memoize_old as memoize;
#[derive(serde::Serialize)] struct S{a:u32,b:u32} impl S{#[memoize] unsafe fn f(Self{a,b}:Self)->u32{a+b} #[memoize] async fn g(s:&Self)->u32{std::future::ready(s.a).await}} #[tokio::main(flavor="current_thread")] async fn main(){for _ in 0..2{assert_eq!(unsafe{S::f(S{a:1,b:2})},3);assert_eq!(S::g(&S{a:4,b:0}).await,4);}}
