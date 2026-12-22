extern crate rullst_core as rullst;
use rullst_macros::memoize;
use rullst_macros::html; #[memoize] fn f((a,b):(String,String))->rullst::html::Markup{html!{<svg><use href={a}/></svg>}} fn main(){for _ in 0..2{assert!(f(("x".into(),"y".into())).as_str().contains("x"));}}
