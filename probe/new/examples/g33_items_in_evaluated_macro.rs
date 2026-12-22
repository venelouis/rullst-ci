extern crate rullst_core as rullst;
use rullst_macros::memoize;
struct S{x:u32} impl S{#[memoize] fn f(&self,a:u32)->String{format!("{}",{struct L(u32);impl L{fn g(&self)->u32{self.0}} L(a).g()})}} fn main(){let _=S{x:1}.x;for _ in 0..2{assert_eq!(S::f(1),"1");}}
