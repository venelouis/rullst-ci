extern crate rullst_core as rullst;
use rullst_macros::memoize;
use std::collections::HashMap;use std::sync::atomic::{AtomicU32,Ordering::SeqCst};static C:AtomicU32=AtomicU32::new(0);#[memoize] fn f(m:&HashMap<u32,u32>)->u32{C.fetch_add(1,SeqCst);m.len() as u32} fn main(){for _ in 0..20{f(&(0..20).map(|i|(i,i)).collect());}println!("HASHMAP runs {} of 20",C.load(SeqCst));}
