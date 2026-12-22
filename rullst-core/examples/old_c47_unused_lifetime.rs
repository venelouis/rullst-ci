extern crate rullst_core as rullst;
use rullst_macros::memoize_old as memoize;
#[memoize] fn f<'a>(a:&str)->String{a.into()} fn main(){for _ in 0..2{assert_eq!(f("x"),"x");}}
