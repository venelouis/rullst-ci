extern crate rullst_core as rullst;
use rullst_macros::memoize_old as memoize;
use std::marker::PhantomData as P;struct S<T:?Sized>(P<T>);impl<T:?Sized>S<T>{#[memoize] fn f()->String{std::any::type_name::<T>().to_string()} fn g()->String{std::any::type_name::<T>().to_string()}} macro_rules! ck{($($t:ty),*)=>{$(assert_eq!(S::<$t>::f(),S::<$t>::g());)*}} fn main(){let _=S::<u8>(P);for _ in 0..2{ck!(fn(&u8),fn(&'static u8),for<'a> fn(&'a u8)->&'a u8,fn(&'static u8)->&'static u8,dyn Fn(&u8),dyn Send,dyn Send+Sync,str,[u8],[u8;3],&'static str,(u8,),u8);}}
