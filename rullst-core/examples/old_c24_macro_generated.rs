extern crate rullst_core as rullst;
use rullst_macros::memoize_old as memoize;
macro_rules! mk{($($t:ident $n:ident),*)=>{$(struct $n; impl $n{#[memoize] fn f(a:u32)->String{format!("{a}{}",stringify!($t))}})*}} mk!(u8 A,u16 B); fn main(){let _=(A,B);for _ in 0..2{assert_eq!(A::f(1),"1u8");assert_eq!(B::f(1),"1u16");}}
