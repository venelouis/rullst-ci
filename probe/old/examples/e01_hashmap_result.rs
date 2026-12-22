extern crate rullst_core as rullst;
use rullst_macros::memoize;
use std::{collections::HashMap,sync::atomic::{AtomicU32,Ordering::SeqCst}};static C:AtomicU32=AtomicU32::new(0);
#[memoize] fn f(kind:u32,n:u64,seed:u64)->HashMap<String,f64>{C.fetch_add(1,SeqCst);let mut s=88172645463325252u64+seed*977;(0..n).map(|i|(format!("k{i}"),loop{s^=s<<13;s^=s>>7;s^=s<<17;let f=match kind{0=>f64::from_bits(s),1=>(s%100000) as f64/7.0,_=>(s%1000000) as f64/100.0};if f.is_finite(){break f}})).collect()}
fn main(){let mut o=String::new();for (k,name) in ["random","i/7","cents"].iter().enumerate(){for n in [10,100,1000]{for seed in 0..20{for _ in 0..2{f(k as u32,n,seed);}}o+=&format!("{name} n={n}: not cached {}/20; ",C.swap(0,SeqCst)-20);}}println!("{o}");}

