#![deny(warnings,clippy::all)]
extern crate rullst_core as rullst;
use rullst_macros::memoize_old as memoize;
#[memoize] fn f(mut a:u32)->u32{a+=1;a} fn main(){for _ in 0..2{assert_eq!(f(1),2);}}
