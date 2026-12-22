extern crate rullst_core as rullst;
use rullst::cache::memory::{MemoValue,is_exact_json}; use serde::Serialize; use serde_json::{Value,ser::{CompactFormatter,Formatter}}; use std::{hint::black_box,io::{self,Write},time::Instant};
struct Check; impl Formatter for Check{fn write_f64<W:?Sized+Write>(&mut self,w:&mut W,v:f64)->io::Result<()>{let mut b=[0u8;32];let n={let mut c=&mut b[..];CompactFormatter.write_f64(&mut c,v)?;32-c.len()};if serde_json::from_slice::<f64>(&b[..n]).is_ok_and(|r|r.to_bits()==v.to_bits()){w.write_all(&b[..n])}else{Err(io::Error::other("x"))}}}
// Simple form: checked text, else the exact Value with the same comparison as the branch.
fn alt(v:&Vec<f64>)->Option<Result<String,Value>>{if !is_exact_json(v){return None}let mut t=Vec::with_capacity(128);if v.serialize(&mut serde_json::Serializer::with_formatter(&mut t,Check)).is_ok(){return Some(Ok(String::from_utf8(t).ok()?))}let x=serde_json::to_value(v).ok()?;let r:Vec<f64>=serde::Deserialize::deserialize(&x).ok()?;(serde_json::to_string(&r).ok()?==serde_json::to_string(v).ok()?).then_some(Err(x))}
fn plain(v:&Vec<f64>)->String{serde_json::to_string(v).unwrap()}
fn t(mut f:impl FnMut())->f64{let mut v:Vec<f64>=(0..11).map(|_|{let s=Instant::now();for _ in 0..3000{f()}s.elapsed().as_nanos() as f64/3000.0}).collect();v.sort_by(f64::total_cmp);v[5]}
fn main(){let mut s=88172645463325252u64;for kind in ["random","i/7","cents"]{let d:Vec<Vec<f64>>=(0..64).map(|_|(0..100).map(|_|loop{s^=s<<13;s^=s>>7;s^=s<<17;let f=match kind{"random"=>f64::from_bits(s),"i/7"=>(s%100000) as f64/7.0,_=>(s%1000000) as f64/100.0};if f.is_finite(){break f}}).collect()).collect();let mut i=0;let mut nx=||{i=(i+1)%64;i};
let p=t(||{black_box(plain(&d[nx()]));});let c=t(||{black_box(d[nx()].to_memo());});let a=t(||{black_box(alt(&d[nx()]));});
let mc:Vec<_>=d.iter().map(|v|v.to_memo().unwrap()).collect();let ma:Vec<_>=d.iter().map(|v|alt(v).unwrap()).collect();
let hc=t(||{black_box(<Vec<f64>>::from_memo(&mc[nx()]));});let ha=t(||{let r:Vec<f64>=match &ma[nx()]{Ok(t)=>serde_json::from_str(t).unwrap(),Err(v)=>serde::Deserialize::deserialize(v).unwrap()};black_box(r);});
println!("ALT {kind}: store plain {p:.0} branch {c:.0} alt {a:.0} ns; read branch {hc:.0} alt {ha:.0} ns; alt used Value for {}/64",ma.iter().filter(|m|m.is_err()).count());}}
