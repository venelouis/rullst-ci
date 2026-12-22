extern crate rullst_core as rullst;
use rullst_macros::memoize;
use tokio::join; #[memoize] async fn f(a:u32)->u32{let (x,y)=join!(std::future::ready(a),std::future::ready(1));x+y} #[tokio::main(flavor="current_thread")] async fn main(){for _ in 0..2{assert_eq!(f(1).await,2);}}
