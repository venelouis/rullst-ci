extern crate rullst_core as rullst;
use rullst_macros::memoize;
#[memoize] fn f<const N:u32>(a:u32)->u32{const N:u32=3;N+a} fn main(){for _ in 0..2{assert_eq!(f(1),4);}}
