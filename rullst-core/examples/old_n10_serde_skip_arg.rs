extern crate rullst_core as rullst;
use rullst_macros::memoize_old as memoize;
use serde::Serialize;#[derive(Serialize)] struct U{id:u32,#[serde(skip)] admin:bool} #[memoize] fn f(u:&U)->bool{let _=u.id;u.admin} fn main(){assert!(f(&U{id:1,admin:true}));assert!(!f(&U{id:1,admin:false}),"SHARED ENTRY");}
