extern crate rullst_core as rullst;
use rullst_macros::memoize_old as memoize;
trait K{const N:&'static str; #[memoize] fn f(a:u32)->String{format!("{a}{}",Self::N)}} struct A;struct B; impl K for A{const N:&'static str="a";} impl K for B{const N:&'static str="b";} fn main(){let _=(A,B);for _ in 0..2{assert_eq!(A::f(1),"1a");assert_eq!(B::f(1),"1b");}}
