extern crate rullst_core as rullst;
use rullst_macros::memoize_old as memoize;
struct S; impl S{#[memoize] fn f(&self,a:u32)->u32{struct L<const N:u32>(u32); impl L<{1+1}>{fn g(&self)->u32{self.0}} L::<2>(a).g()+1}} fn main(){let _=S;for _ in 0..2{assert_eq!(S::f(1),2);}}
