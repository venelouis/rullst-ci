extern crate rullst_core as rullst;
use rullst_macros::memoize_old as memoize;
#[memoize] fn f(a:u32)->u32{#![allow(unused)] let z=1; a+1} fn main(){for _ in 0..2{assert_eq!(f(1),2);}}
