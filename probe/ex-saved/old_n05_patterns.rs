extern crate rullst_core as rullst;
use rullst_macros::memoize_old as memoize;
use serde::Serialize; #[derive(Serialize,Clone,Copy)] struct P{x:u32,y:u32} #[memoize] fn f(ref r:u32,w@(a,_):(u32,u32),&k:&u32,P{x:px,..}:P,[h,t@..]:[u32;3])->String{format!("{}{}{}{}{}{}{:?}",r,w.1,a,k,px,h,t)} fn main(){let p=P{x:5,y:1};let _=p.y;for _ in 0..2{assert_eq!(f(1,(2,3),&4,p,[6,7,8]),"132456[7, 8]");}}
