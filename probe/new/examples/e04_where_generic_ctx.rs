extern crate rullst_core as rullst;
use rullst_macros::memoize;
struct S<T>(T); impl<T> S<T>{#[memoize] fn f(a:u32)->u32 where T:Copy{a+1} fn g(a:u32)->u32{Self::f(a)}} fn main(){let _=S(1);for _ in 0..2{assert_eq!(S::<u8>::g(1),2);}}
