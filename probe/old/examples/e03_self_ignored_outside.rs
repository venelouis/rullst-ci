extern crate rullst_core as rullst;
use rullst_macros::memoize;
macro_rules! m{($($t:tt)*)=>{1}} struct S; impl S{#[memoize] fn f(&self,a:u32)->u32{m!(self)+a}} fn main(){let _=S;for _ in 0..2{assert_eq!(S::f(1),2);}}
