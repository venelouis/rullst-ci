extern crate rullst_core as rullst;
use rullst_macros::memoize_old as memoize;
struct S; #[memoize] fn f(a:u32)->u32{ #[derive(serde::Serialize)] struct T{a:u32} let t=T{a}; t.a+1} fn main(){let _=S;for _ in 0..2{assert_eq!(f(1),2);}}
