extern crate rullst_core as rullst;
use rullst_macros::memoize;
#[memoize] #[cfg(target_feature="avx512f")] fn f(a:u32)->u32{a+100} #[memoize] #[cfg(not(target_feature="avx512f"))] fn f(a:u32)->u32{a+1} fn main(){for _ in 0..2{assert_eq!(f(1),2);}}
