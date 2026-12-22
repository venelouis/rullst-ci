extern crate rullst_core as rullst;
use rullst_macros::memoize_old as memoize;
use rullst::html::Markup; #[memoize] fn f(a:u32)->Markup{Markup::from_trusted(format!("<b>{a}</b>"))} fn main(){for _ in 0..2{assert_eq!(f(1).as_str(),"<b>1</b>");}}
