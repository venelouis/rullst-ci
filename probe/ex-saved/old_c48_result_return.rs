extern crate rullst_core as rullst;
use rullst_macros::memoize_old as memoize;
#[memoize] fn f(a:u32)->Result<u32,String>{if a==0{return Err("z".into())} let x:u32="5".parse::<u32>().map_err(|e|e.to_string())?; Ok(x+a)} fn main(){for _ in 0..2{assert_eq!(f(1),Ok(6));assert!(f(0).is_err());}}
