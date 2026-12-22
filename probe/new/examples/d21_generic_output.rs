extern crate rullst_core as rullst;
use rullst_macros::memoize;
use serde::{Serialize,de::DeserializeOwned};struct G<T>(T);impl<T:Serialize+DeserializeOwned+Default+std::fmt::Debug> G<T>{#[memoize] fn f(a:u32)->Option<T>{let _=a;Some(T::default())}} fn main(){let _=G(1);for _ in 0..2{assert_eq!(G::<String>::f(1),Some(String::new()));assert_eq!(G::<u8>::f(1),Some(0));}}
