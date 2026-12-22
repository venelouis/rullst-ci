extern crate rullst_core as rullst;
use rullst_macros::memoize_old as memoize;
#[memoize] fn f(result:u32,arguments:u32,cached:u32,serialized:u32,cache_key:u32)->u32{result*10000+arguments*1000+cached*100+serialized*10+cache_key} fn main(){for _ in 0..2{assert_eq!(f(1,2,3,4,5),12345);}}
