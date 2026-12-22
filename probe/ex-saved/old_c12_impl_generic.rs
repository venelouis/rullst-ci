extern crate rullst_core as rullst;
use rullst_macros::memoize_old as memoize;
use std::marker::PhantomData; struct S<T>(PhantomData<T>); impl<T> S<T>{#[memoize] fn f(a:u32)->String{format!("{a}{}",std::any::type_name::<T>())}} fn main(){let _=S::<u8>(PhantomData);for _ in 0..2{assert_eq!(S::<u8>::f(1),"1u8");assert_eq!(S::<u16>::f(1),"1u16");}}
