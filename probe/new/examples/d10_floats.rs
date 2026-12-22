extern crate rullst_core as rullst;
use rullst_macros::memoize;
use serde::{Serialize,Deserialize}; use std::collections::{BTreeMap,HashMap}; use std::sync::atomic::{AtomicU64,Ordering::SeqCst};
static RUNS:AtomicU64=AtomicU64::new(0);
#[derive(Serialize,Deserialize,Clone,Debug)] enum E{Unit,New(f64),Tup(f32,f64),St{x:f64}}
#[derive(Serialize,Deserialize,Clone,Debug)] #[serde(untagged)] enum U{A{q:f64},B(f64),C(Vec<f32>)}
#[derive(Serialize,Deserialize,Clone,Debug)] #[serde(tag="t")] enum I{A{q:f64},B{r:f32}}
#[derive(Serialize,Deserialize,Clone,Debug)] struct Fl{k:f64}
#[derive(Serialize,Deserialize,Clone,Debug)] struct S{z:f64,a:f32,o:Option<f64>,oo:Option<Vec<Option<f64>>>,m:BTreeMap<String,f64>,h:HashMap<String,f64>,e:E,n:E,tt:E,u:U,ub:U,uc:U,i:I,ib:I,#[serde(flatten)] fl:Fl,v:serde_json::Value,arr:[f64;2],text:String}
fn mk(b:u64)->S{let x=f64::from_bits(b);let y=x as f32;S{z:x,a:y,o:Some(x),oo:Some(vec![Some(x),None]),m:[("b".into(),x),("a".into(),x)].into(),h:[("k".into(),x)].into(),e:E::New(x),n:E::Tup(y,x),tt:E::St{x},u:U::A{q:x},ub:U::B(x),uc:U::C(vec![y]),i:I::A{q:x},ib:I::B{r:y},fl:Fl{k:x},v:serde_json::json!({"z":x,"a":[x]}),arr:[x,-x],text:format!("{x}")}}
fn dig(s:&S)->String{format!("{s:?}")}
#[memoize] fn whole(b:u64)->S{RUNS.fetch_add(1,SeqCst);mk(b)}
#[memoize] fn one(b:u64)->f64{RUNS.fetch_add(1,SeqCst);f64::from_bits(b)}
#[memoize] fn single(b:u32)->f32{RUNS.fetch_add(1,SeqCst);f32::from_bits(b)}
#[memoize] fn opt(b:u64)->Option<f64>{RUNS.fetch_add(1,SeqCst);Some(f64::from_bits(b))}
#[memoize] fn res(b:u64)->Result<f64,f32>{RUNS.fetch_add(1,SeqCst);if b&1==0{Ok(f64::from_bits(b))}else{Err(f64::from_bits(b) as f32)}}
#[memoize] fn arg(x:f64)->u64{x.to_bits()} #[memoize] fn arg32(x:&[Option<f32>])->Vec<u32>{x.iter().map(|x|x.map_or(0,f32::to_bits)).collect()}
fn r()->u64{RUNS.swap(0,SeqCst)}
fn main(){let mut s=0x9E37_79B9_7F4A_7C15u64;let mut v=vec![0.0f64,-0.0,f64::MIN_POSITIVE,5e-324,-5e-324,f64::MAX,f64::MIN,f64::EPSILON,1e22,1e23,9007199254740993.0,f64::NAN,-f64::NAN,f64::from_bits(0x7ff0000000000001),f64::INFINITY,f64::NEG_INFINITY,0.1,1e-5,1e16,123456789012345680.0,1e300].iter().map(|x|x.to_bits()).collect::<Vec<_>>();
for i in 0..60000u64{s^=s<<13;s^=s>>7;s^=s<<17;v.push(match i%5{0=>s,1=>s>>12,2=>((i as f64)/7.0).to_bits(),3=>((s%1000000) as f64/100.0).to_bits(),_=>f64::from(f32::from_bits(s as u32)).to_bits()});}
let mut bad=[0u32;8];let mut ex=String::new();let mut runs=[0u64;5];let mut n=0u64;
for &b in &v{n+=1;let nan=f64::from_bits(b).is_nan();
one(b);let g=one(b);runs[0]+=r();if g.to_bits()!=b{bad[0]+=1;ex=format!("one {b:x}");}
let y=(f64::from_bits(b) as f32).to_bits();single(y);let g=single(y);runs[1]+=r();if g.to_bits()!=y{bad[1]+=1;ex=format!("f32 {y:x}");}
opt(b);let g=opt(b);runs[2]+=r();if g.map(f64::to_bits)!=Some(b){bad[2]+=1;ex=format!("opt {b:x}");}
let e=if b&1==0{Ok(b)}else{Err((f64::from_bits(b) as f32).to_bits())};res(b);let g=res(b);runs[3]+=r();if g.map(f64::to_bits).map_err(f32::to_bits)!=e{bad[3]+=1;}
if !nan&&n%8<3||n<30{whole(b);let g=whole(b);runs[4]+=r();if dig(&g)!=dig(&mk(b)){bad[4]+=1;ex=format!("whole {b:x} {}",dig(&g));}}
arg(f64::from_bits(b));if arg(f64::from_bits(b))!=b{bad[5]+=1;ex=format!("arg {b:x}");}
let q=[Some(f32::from_bits(y)),None];arg32(&q);if arg32(&q)!=[y,0]{bad[6]+=1;ex=format!("arg32 {y:x}");}}
println!("FLOATS n={n} bad one/f32/opt/res/whole/arg/arg32={bad:?} runs (n = all cached, 2n = none)={runs:?} {}",&ex[..ex.len().min(200)]);}

