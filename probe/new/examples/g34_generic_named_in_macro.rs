extern crate rullst_core as rullst;
use rullst_macros::memoize;
#[memoize] fn f<T>(a:u32)->Vec<u32>{vec![{fn g<T>(t:T)->T{t} g(a)}]} fn main(){for _ in 0..2{assert_eq!(f(1),[1]);}}
