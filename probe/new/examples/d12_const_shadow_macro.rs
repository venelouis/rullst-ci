extern crate rullst_core as rullst;
use rullst_macros::memoize;
const N:usize=9; macro_rules! own{($n:ident)=>{$n}} #[memoize] fn f<const N:usize>(a:usize)->usize{own!(N)+a} fn main(){for _ in 0..2{assert_eq!(f::<3>(1),4);assert_eq!(f::<4>(1),5);}let _=N;}
