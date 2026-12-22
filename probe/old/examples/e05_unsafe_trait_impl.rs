extern crate rullst_core as rullst;
use rullst_macros::memoize;
trait K{unsafe fn f(a:u32)->u32;} struct S; impl K for S{#[memoize] unsafe fn f(a:u32)->u32{a+1}} fn main(){let _=S;for _ in 0..2{assert_eq!(unsafe{S::f(1)},2);}}
