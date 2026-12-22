extern crate rullst_core as rullst;
use rullst_macros::memoize_old as memoize;
#[memoize] fn f(b:u64)->f64{f64::from_bits(b)} fn main(){let mut s=88172645463325252u64;let(mut bad,mut n)=(0,0);let mut ex=0.0;for _ in 0..200000{s^=s<<13;s^=s>>7;s^=s<<17;let v=f64::from_bits(s);if !v.is_finite(){continue} n+=1;let a=f(s);let b=f(s);if a.to_bits()!=b.to_bits(){bad+=1;ex=a;}} println!("FLOAT bad {bad} of {n}, e.g. {ex:e}");let mut c=0;for i in 1..100000u64{let v=(i as f64)/7.0;f(v.to_bits());if f(v.to_bits())!=v{c+=1}} println!("FLOAT i/7 bad {c} of 100000");}
