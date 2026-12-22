extern crate rullst_core as rullst;
use rullst_macros::memoize_old as memoize;
struct S<'a>(&'a str); impl<'a> S<'a>{#[memoize] fn f(x:&'a str)->String{S(x).0.to_uppercase()}} fn main(){for _ in 0..2{let s=String::from("ab");assert_eq!(S::f(&s),"AB");}}
