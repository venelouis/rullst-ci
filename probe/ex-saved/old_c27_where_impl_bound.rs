extern crate rullst_core as rullst;
use rullst_macros::memoize_old as memoize;
use std::marker::PhantomData; struct S<T>(PhantomData<T>); impl<T> S<T>{#[memoize] fn f(a:u32)->u32 where T:Copy{a+1}} fn main(){let _=S::<u8>(PhantomData);assert_eq!(S::<String>::f(1),2);}
