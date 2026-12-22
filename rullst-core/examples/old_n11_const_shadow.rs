extern crate rullst_core as rullst;
use rullst_macros::memoize_old as memoize;
const N:usize=9; #[memoize] fn f<const N:usize>(a:u32)->String{format!("{a}-{N}")} fn main(){for _ in 0..2{assert_eq!(f::<3>(1),"1-3");}}
