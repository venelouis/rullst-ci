extern crate rullst_core as rullst;
use rullst_macros::memoize_old as memoize;
mod a{pub fn h()->u32{1}} struct S; impl S{#[memoize] fn f(&self,x:u32)->u32{use crate::a::{self}; a::h()+x}} fn main(){let _=S;for _ in 0..2{assert_eq!(S::f(1),2);}}
