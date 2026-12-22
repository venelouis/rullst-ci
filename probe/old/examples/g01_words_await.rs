#![allow(warnings)]
extern crate rullst_core as rullst;
use rullst_macros::memoize;
use rullst_macros::html; use rullst::html::Markup; #[memoize] async fn a0(a:u32)->Markup{html!{<p>The use {std::future::ready(a).await} now</p>}}
#[memoize] async fn a1(a:u32)->Markup{html!{<p>The type of {std::future::ready(a).await} now</p>}}
#[memoize] async fn a2(a:u32)->Markup{html!{<p>The mod {std::future::ready(a).await} now</p>}}
#[memoize] async fn a3(a:u32)->Markup{html!{<p>The fn name {std::future::ready(a).await} now</p>}}
#[memoize] async fn a4(a:u32)->Markup{html!{<p>The enum value {std::future::ready(a).await} now</p>}}
#[memoize] async fn a5(a:u32)->Markup{html!{<p>The struct field {std::future::ready(a).await} now</p>}}
#[memoize] async fn a6(a:u32)->Markup{html!{<p>The impl {std::future::ready(a).await} now</p>}}
#[memoize] async fn a7(a:u32)->Markup{html!{<p>The trait {std::future::ready(a).await} now</p>}}
#[memoize] async fn a8(a:u32)->Markup{html!{<p>The async {std::future::ready(a).await} now</p>}}
#[memoize] async fn a9(a:u32)->Markup{html!{<p>The async fn name {std::future::ready(a).await} now</p>}}
#[memoize] async fn a10(a:u32)->Markup{html!{<p>The async move {std::future::ready(a).await} now</p>}}
#[memoize] async fn a11(a:u32)->Markup{html!{<p>The const {std::future::ready(a).await} now</p>}}
#[memoize] async fn a12(a:u32)->Markup{html!{<p>The const X {std::future::ready(a).await} now</p>}}
#[memoize] async fn a13(a:u32)->Markup{html!{<p>The static {std::future::ready(a).await} now</p>}}
#[memoize] async fn a14(a:u32)->Markup{html!{<p>The static X {std::future::ready(a).await} now</p>}}
#[memoize] async fn a15(a:u32)->Markup{html!{<p>The union U {std::future::ready(a).await} now</p>}}
#[memoize] async fn a16(a:u32)->Markup{html!{<p>The extern {std::future::ready(a).await} now</p>}}
#[memoize] async fn a17(a:u32)->Markup{html!{<p>The unsafe {std::future::ready(a).await} now</p>}}
#[memoize] async fn a18(a:u32)->Markup{html!{<p>The macro_rules {std::future::ready(a).await} now</p>}}
#[memoize] async fn a19(a:u32)->Markup{html!{<p>The pub {std::future::ready(a).await} now</p>}}
#[memoize] async fn a20(a:u32)->Markup{html!{<p>The pub fn x {std::future::ready(a).await} now</p>}}
#[memoize] async fn a21(a:u32)->Markup{html!{<p>The crate {std::future::ready(a).await} now</p>}}
#[memoize] async fn a22(a:u32)->Markup{html!{<p>The where {std::future::ready(a).await} now</p>}}
#[memoize] async fn a23(a:u32)->Markup{html!{<p>The let x {std::future::ready(a).await} now</p>}}
#[memoize] async fn a24(a:u32)->Markup{html!{<p>The dyn {std::future::ready(a).await} now</p>}}
#[memoize] async fn a25(a:u32)->Markup{html!{<p>The move {std::future::ready(a).await} now</p>}}
#[memoize] async fn a26(a:u32)->Markup{html!{<p>The as {std::future::ready(a).await} now</p>}}
#[memoize] async fn a27(a:u32)->Markup{html!{<p>The in {std::future::ready(a).await} now</p>}}
#[memoize] async fn a28(a:u32)->Markup{html!{<p>The ref {std::future::ready(a).await} now</p>}}
#[memoize] async fn a29(a:u32)->Markup{html!{<p>The loop {std::future::ready(a).await} now</p>}}
#[memoize] async fn a30(a:u32)->Markup{html!{<p>The return {std::future::ready(a).await} now</p>}}
#[memoize] async fn a31(a:u32)->Markup{html!{<p>The mut {std::future::ready(a).await} now</p>}}
#[tokio::main(flavor="current_thread")] async fn main(){for _ in 0..2{assert_eq!(a0(41).await.as_str(),"<p>The use 41 now</p>");assert_eq!(a1(41).await.as_str(),"<p>The type of 41 now</p>");assert_eq!(a2(41).await.as_str(),"<p>The mod 41 now</p>");assert_eq!(a3(41).await.as_str(),"<p>The fn name 41 now</p>");assert_eq!(a4(41).await.as_str(),"<p>The enum value 41 now</p>");assert_eq!(a5(41).await.as_str(),"<p>The struct field 41 now</p>");assert_eq!(a6(41).await.as_str(),"<p>The impl 41 now</p>");assert_eq!(a7(41).await.as_str(),"<p>The trait 41 now</p>");assert_eq!(a8(41).await.as_str(),"<p>The async 41 now</p>");assert_eq!(a9(41).await.as_str(),"<p>The async fn name 41 now</p>");assert_eq!(a10(41).await.as_str(),"<p>The async move 41 now</p>");assert_eq!(a11(41).await.as_str(),"<p>The const 41 now</p>");assert_eq!(a12(41).await.as_str(),"<p>The const X 41 now</p>");assert_eq!(a13(41).await.as_str(),"<p>The static 41 now</p>");assert_eq!(a14(41).await.as_str(),"<p>The static X 41 now</p>");assert_eq!(a15(41).await.as_str(),"<p>The union U 41 now</p>");assert_eq!(a16(41).await.as_str(),"<p>The extern 41 now</p>");assert_eq!(a17(41).await.as_str(),"<p>The unsafe 41 now</p>");assert_eq!(a18(41).await.as_str(),"<p>The macro_rules 41 now</p>");assert_eq!(a19(41).await.as_str(),"<p>The pub 41 now</p>");assert_eq!(a20(41).await.as_str(),"<p>The pub fn x 41 now</p>");assert_eq!(a21(41).await.as_str(),"<p>The crate 41 now</p>");assert_eq!(a22(41).await.as_str(),"<p>The where 41 now</p>");assert_eq!(a23(41).await.as_str(),"<p>The let x 41 now</p>");assert_eq!(a24(41).await.as_str(),"<p>The dyn 41 now</p>");assert_eq!(a25(41).await.as_str(),"<p>The move 41 now</p>");assert_eq!(a26(41).await.as_str(),"<p>The as 41 now</p>");assert_eq!(a27(41).await.as_str(),"<p>The in 41 now</p>");assert_eq!(a28(41).await.as_str(),"<p>The ref 41 now</p>");assert_eq!(a29(41).await.as_str(),"<p>The loop 41 now</p>");assert_eq!(a30(41).await.as_str(),"<p>The return 41 now</p>");assert_eq!(a31(41).await.as_str(),"<p>The mut 41 now</p>");}}
