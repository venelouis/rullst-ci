extern crate rullst_core as rullst;
use rullst_macros::memoize;
use std::borrow::Cow;#[memoize] fn f(a:&str)->Cow<'_,str>{Cow::Owned(a.to_uppercase())} fn main(){for _ in 0..2{assert_eq!(f("a"),"A");}}
