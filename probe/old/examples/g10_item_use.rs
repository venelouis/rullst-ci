#![allow(warnings)]
extern crate rullst_core as rullst;
use rullst_macros::memoize;
struct S{x:u32} impl S{#[memoize] fn f(&self,a:u32)->u32{use std::fmt::{self,Write}; let mut z=String::new(); let _:fmt::Result=write!(z,"a"); a+1} #[memoize] async fn h(&self,a:u32)->u32{use std::fmt::{self,Write}; let mut z=String::new(); let _:fmt::Result=write!(z,"a"); a+2}} #[memoize] async fn g(a:u32)->u32{use std::fmt::{self,Write}; let mut z=String::new(); let _:fmt::Result=write!(z,"a"); a+1} fn main(){for _ in 0..2{assert_eq!(S::f(1),2);assert_eq!(S::h(1),3);assert_eq!(g(1),2);}}
