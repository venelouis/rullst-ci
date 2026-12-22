extern crate rullst_core as rullst;
use rullst_macros::memoize_old as memoize;
struct S(u32); impl std::fmt::Display for S{fn fmt(&self,f:&mut std::fmt::Formatter)->std::fmt::Result{write!(f,"{}",self.0)}} impl S{#[memoize] fn f(&self)->String{format!("{self}")}} fn main(){assert_eq!(S(1).f(),"1");}
