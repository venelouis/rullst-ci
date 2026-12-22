extern crate rullst_core as rullst;
use rullst_macros::memoize_old as memoize;
#[memoize] #[must_use] fn f(a:u32)->u32{a+1} fn main(){f(1);assert_eq!(f(1),2);}
