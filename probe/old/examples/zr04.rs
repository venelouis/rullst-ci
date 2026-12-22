#![allow(warnings)]
extern crate rullst_core as rullst;
use rullst_macros::memoize;
use rullst_macros::html; use rullst::html::Markup; macro_rules! own{($e:expr)=>{$e}} macro_rules! tracing_like{($($t:tt)*)=>{format!($($t)*)}} macro_rules! nested{(use $($t:tt)*)=>{($($t)*).to_string()}} #[derive(Debug)] struct S{x:u32} impl std::fmt::Display for S{fn fmt(&self,f:&mut std::fmt::Formatter)->std::fmt::Result{write!(f,"{}",self.x)}} impl S{fn name(&self)->String{self.x.to_string()} #[memoize] fn f(&self)->String{use std::fmt::{self}; let _:Option<fmt::Error>=None; self.x.to_string()}} fn main(){let (a,b)=(S{x:1}.f(),S{x:2}.f());assert!(a!=b,"SHARED BETWEEN SELVES");}
