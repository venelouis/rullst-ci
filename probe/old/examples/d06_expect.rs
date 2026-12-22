extern crate rullst_core as rullst;
use rullst_macros::memoize;
#[memoize] #[expect(unused_variables)] fn f(a:u32,b:u32)->u32{let c=a;c+1} fn main(){for _ in 0..2{assert_eq!(f(1,2),2);}}
