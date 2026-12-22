extern crate rullst_core as rullst;
use rullst_macros::memoize_old as memoize;
#[memoize] fn f(a:[u8;3],b:&[u8],c:Option<&str>,d:&mut u32)->String{*d+=1;format!("{a:?}{b:?}{c:?}{d}")} fn main(){for _ in 0..2{let mut d=1;assert_eq!(f([1;3],&[2],Some("x"),&mut d),"[1, 1, 1][2]Some(\"x\")2");}}
