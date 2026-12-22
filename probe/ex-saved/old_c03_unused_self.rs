extern crate rullst_core as rullst;
use rullst_macros::memoize_old as memoize;
struct S; impl S{ fn k()->u32{7} #[memoize] fn f(&self,a:u32)->u32{Self::k()+a} } fn main(){let _=S; for _ in 0..2{assert_eq!(S::f(1),8);}}
