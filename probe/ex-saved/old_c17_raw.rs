extern crate rullst_core as rullst;
use rullst_macros::memoize_old as memoize;
#[memoize] fn r#match(r#type:u32)->u32{r#type+1} fn main(){for _ in 0..2{assert_eq!(r#match(1),2);}}
