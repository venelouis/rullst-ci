extern crate rullst_core as rullst;
use rullst_macros::memoize_old as memoize;
#[memoize] fn f(a:u32)->u32{a+1} fn main(){let g:fn(u32)->u32=f;assert_eq!([1u32,2].map(g),[2,3]);std::thread::spawn(||f(1)).join().unwrap();}
