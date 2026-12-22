extern crate rullst_core as rullst;
use rullst_macros::memoize_old as memoize;
use serde::Serialize; #[memoize] fn f(a:impl Serialize+std::fmt::Display)->String{format!("{a}")} fn main(){for _ in 0..2{assert_eq!(f(1u8),"1");assert_eq!(f("1"),"1");}}
