extern crate rullst_core as rullst;
use rullst_macros::memoize_old as memoize;
use serde::Serialize;#[memoize] async fn f<T:Serialize+Sync+Send,const N:usize>(a:&T)->usize where T:Copy{tokio::task::yield_now().await;std::mem::size_of_val(a)*N} #[tokio::main(flavor="current_thread")] async fn main(){for _ in 0..2{assert_eq!(f::<_,1>(&1u8).await,1);assert_eq!(f::<_,2>(&1u8).await,2);assert_eq!(f::<_,1>(&1u64).await,8);}}
