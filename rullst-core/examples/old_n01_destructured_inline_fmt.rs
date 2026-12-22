extern crate rullst_core as rullst;
use rullst_macros::memoize_old as memoize;
#[memoize] fn f((a,b):(i32,i32))->String{format!("{a}-{b}")} fn main(){for _ in 0..2{assert_eq!(f((1,2)),"1-2");}}
