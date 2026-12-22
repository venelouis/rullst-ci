extern crate rullst_core as rullst;
use rullst_macros::memoize_old as memoize;
struct S; impl S{#[memoize] fn f(&self,a:u32)->u32{macro_rules! m{(self)=>{1}} m!(self)+a}} fn main(){let _=S;for _ in 0..2{assert_eq!(S::f(1),2);}}
