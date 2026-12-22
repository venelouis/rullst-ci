#![deny(warnings,missing_docs,unreachable_pub,unused_qualifications,clippy::all)]
#![forbid(unsafe_code)]
//! x
extern crate rullst_core as rullst;
use rullst_macros::memoize;
/// doc
#[memoize] pub fn f(a:u32)->u32{let b=a;b+1} fn main(){for _ in 0..2{assert_eq!(f(1),2);}}
