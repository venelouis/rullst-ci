extern crate rullst_core as rullst;
use rullst_macros::memoize as memoize;
macro_rules! join{($a:expr,$b:expr)=>{format!("{}{}",$a,$b)}} #[memoize] async fn f(a:u32)->String{join!(a,"x")} fn main(){for _ in 0..2{assert_eq!(f(1),"1x");}}
