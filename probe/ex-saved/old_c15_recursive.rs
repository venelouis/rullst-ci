extern crate rullst_core as rullst;
use rullst_macros::memoize_old as memoize;
#[memoize] fn f(n:u64)->u64{if n<2{n}else{f(n-1)+f(n-2)}} fn main(){for _ in 0..2{assert_eq!(f(80),23416728348467685);}}
