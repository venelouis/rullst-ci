extern crate rullst_core as rullst;
use rullst_macros::memoize_old as memoize;
#[memoize] #[unsafe(no_mangle)] fn probe_f(a:u32)->u32{a+1} #[memoize] #[cold] fn g(a:u32)->u32{a+2} fn main(){for _ in 0..2{assert_eq!(probe_f(1),2);assert_eq!(g(1),3);}}
