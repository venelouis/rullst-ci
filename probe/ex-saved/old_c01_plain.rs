extern crate rullst_core as rullst;
use rullst_macros::memoize_old as memoize;
#[memoize] pub fn f(a:i32,b:&str)->String{format!("{a}{b}")} fn main(){for _ in 0..2{assert_eq!(f(1,"x"),"1x");}}
