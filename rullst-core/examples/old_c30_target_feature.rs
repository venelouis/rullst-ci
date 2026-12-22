extern crate rullst_core as rullst;
use rullst_macros::memoize_old as memoize;
#[memoize] #[target_feature(enable="avx2")] fn f(a:u32)->u32{a+1} fn main(){assert_eq!(f(1),2);}
