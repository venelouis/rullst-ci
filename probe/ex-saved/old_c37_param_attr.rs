extern crate rullst_core as rullst;
use rullst_macros::memoize_old as memoize;
#[memoize] fn f(#[allow(unused)] a:u32)->u32{2} fn main(){for _ in 0..2{assert_eq!(f(1),2);}}
