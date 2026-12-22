#![allow(warnings)]
extern crate rullst_core as rullst;
use rullst_macros::memoize;
struct S{x:u32} impl S{#[memoize] fn f(&self,a:u32)->u32{trait R{fn g(&self)->u32{let _=self;1}} impl R for u8{} a+1} #[memoize] async fn h(&self,a:u32)->u32{trait R{fn g(&self)->u32{let _=self;1}} impl R for u8{} a+2}} #[memoize] async fn g(a:u32)->u32{trait R{fn g(&self)->u32{let _=self;1}} impl R for u8{} a+1} fn main(){for _ in 0..2{assert_eq!(S::f(1),2);assert_eq!(S::h(1),3);assert_eq!(g(1),2);}}
