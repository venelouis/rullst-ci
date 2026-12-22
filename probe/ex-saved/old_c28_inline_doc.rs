extern crate rullst_core as rullst;
use rullst_macros::memoize_old as memoize;
/// doc
#[memoize] #[inline(never)] #[track_caller] fn f(a:u32)->u32{a+1} fn main(){for _ in 0..2{assert_eq!(f(1),2);}}
