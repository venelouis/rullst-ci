extern crate rullst_core as rullst;
use rullst_macros::memoize; use std::{hint::black_box,time::Instant};
#[memoize] fn n2(a:u32,b:&str)->String{format!("{a}{b}")} #[memoize] fn n0()->u32{7}
#[memoize] fn miss(k:u64,v:&u8)->Vec<f64>{let _=v;VALS.with(|x|x.borrow()[(k%64) as usize].clone())}
#[memoize] fn hit(k:u32)->Vec<f64>{VALS.with(|x|x.borrow()[k as usize].clone())}
thread_local!{static VALS:std::cell::RefCell<Vec<Vec<f64>>> =const{std::cell::RefCell::new(vec![])};}
fn med(mut v:Vec<f64>)->f64{v.sort_by(f64::total_cmp);v[v.len()/2]}
fn t(n:u32,mut f:impl FnMut())->f64{med((0..11).map(|_|{let s=Instant::now();for _ in 0..n{f()}s.elapsed().as_nanos() as f64/f64::from(n)}).collect())}
fn main(){let mut s=88172645463325252u64;let mut k=0u64;let v="BENCH";
println!("{v} hit0 {:.0} hit2 {:.0}",t(200000,||{black_box(n0());}),t(200000,||{black_box(n2(black_box(5),black_box("hello")));}));
for kind in ["random","i/7","cents"]{VALS.with(|x|*x.borrow_mut()=(0..64).map(|_|(0..100).map(|_|loop{s^=s<<13;s^=s>>7;s^=s<<17;let f=match kind{"random"=>f64::from_bits(s),"i/7"=>(s%100000) as f64/7.0,_=>(s%1000000) as f64/100.0};if f.is_finite(){break f}}).collect()).collect());
println!("{v} vec100 {kind}: miss {:.0} ns, hit {:.0} ns",t(3000,||{k+=1;black_box(miss(k,&1));}),{let base=match kind{"random"=>0,"i/7"=>20,_=>40};hit(base);t(20000,||{black_box(hit(base));})});}}
