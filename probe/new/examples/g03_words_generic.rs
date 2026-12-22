#![allow(warnings)]
extern crate rullst_core as rullst;
use rullst_macros::memoize;
use rullst_macros::html; use rullst::html::Markup; #[memoize] fn c0<const N:usize>(q:u32)->Markup{html!{<p>The use {N} now</p>}}
#[memoize] fn c1<const N:usize>(q:u32)->Markup{html!{<p>The type of {N} now</p>}}
#[memoize] fn c2<const N:usize>(q:u32)->Markup{html!{<p>The mod {N} now</p>}}
#[memoize] fn c3<const N:usize>(q:u32)->Markup{html!{<p>The fn name {N} now</p>}}
#[memoize] fn c4<const N:usize>(q:u32)->Markup{html!{<p>The enum value {N} now</p>}}
#[memoize] fn c5<const N:usize>(q:u32)->Markup{html!{<p>The struct field {N} now</p>}}
#[memoize] fn c6<const N:usize>(q:u32)->Markup{html!{<p>The impl {N} now</p>}}
#[memoize] fn c7<const N:usize>(q:u32)->Markup{html!{<p>The trait {N} now</p>}}
#[memoize] fn c8<const N:usize>(q:u32)->Markup{html!{<p>The async {N} now</p>}}
#[memoize] fn c9<const N:usize>(q:u32)->Markup{html!{<p>The async fn name {N} now</p>}}
#[memoize] fn c10<const N:usize>(q:u32)->Markup{html!{<p>The async move {N} now</p>}}
#[memoize] fn c11<const N:usize>(q:u32)->Markup{html!{<p>The const {N} now</p>}}
#[memoize] fn c12<const N:usize>(q:u32)->Markup{html!{<p>The const X {N} now</p>}}
#[memoize] fn c13<const N:usize>(q:u32)->Markup{html!{<p>The static {N} now</p>}}
#[memoize] fn c14<const N:usize>(q:u32)->Markup{html!{<p>The static X {N} now</p>}}
#[memoize] fn c15<const N:usize>(q:u32)->Markup{html!{<p>The union U {N} now</p>}}
#[memoize] fn c16<const N:usize>(q:u32)->Markup{html!{<p>The extern {N} now</p>}}
#[memoize] fn c17<const N:usize>(q:u32)->Markup{html!{<p>The unsafe {N} now</p>}}
#[memoize] fn c18<const N:usize>(q:u32)->Markup{html!{<p>The macro_rules {N} now</p>}}
#[memoize] fn c19<const N:usize>(q:u32)->Markup{html!{<p>The pub {N} now</p>}}
#[memoize] fn c20<const N:usize>(q:u32)->Markup{html!{<p>The pub fn x {N} now</p>}}
#[memoize] fn c21<const N:usize>(q:u32)->Markup{html!{<p>The crate {N} now</p>}}
#[memoize] fn c22<const N:usize>(q:u32)->Markup{html!{<p>The where {N} now</p>}}
#[memoize] fn c23<const N:usize>(q:u32)->Markup{html!{<p>The let x {N} now</p>}}
#[memoize] fn c24<const N:usize>(q:u32)->Markup{html!{<p>The dyn {N} now</p>}}
#[memoize] fn c25<const N:usize>(q:u32)->Markup{html!{<p>The move {N} now</p>}}
#[memoize] fn c26<const N:usize>(q:u32)->Markup{html!{<p>The as {N} now</p>}}
#[memoize] fn c27<const N:usize>(q:u32)->Markup{html!{<p>The in {N} now</p>}}
#[memoize] fn c28<const N:usize>(q:u32)->Markup{html!{<p>The ref {N} now</p>}}
#[memoize] fn c29<const N:usize>(q:u32)->Markup{html!{<p>The loop {N} now</p>}}
#[memoize] fn c30<const N:usize>(q:u32)->Markup{html!{<p>The return {N} now</p>}}
#[memoize] fn c31<const N:usize>(q:u32)->Markup{html!{<p>The mut {N} now</p>}}
fn main(){for _ in 0..2{assert!(c0::<41>(1).as_str().contains("41"));assert!(c0::<42>(1).as_str().contains("42"));assert!(c1::<41>(1).as_str().contains("41"));assert!(c1::<42>(1).as_str().contains("42"));assert!(c2::<41>(1).as_str().contains("41"));assert!(c2::<42>(1).as_str().contains("42"));assert!(c3::<41>(1).as_str().contains("41"));assert!(c3::<42>(1).as_str().contains("42"));assert!(c4::<41>(1).as_str().contains("41"));assert!(c4::<42>(1).as_str().contains("42"));assert!(c5::<41>(1).as_str().contains("41"));assert!(c5::<42>(1).as_str().contains("42"));assert!(c6::<41>(1).as_str().contains("41"));assert!(c6::<42>(1).as_str().contains("42"));assert!(c7::<41>(1).as_str().contains("41"));assert!(c7::<42>(1).as_str().contains("42"));assert!(c8::<41>(1).as_str().contains("41"));assert!(c8::<42>(1).as_str().contains("42"));assert!(c9::<41>(1).as_str().contains("41"));assert!(c9::<42>(1).as_str().contains("42"));assert!(c10::<41>(1).as_str().contains("41"));assert!(c10::<42>(1).as_str().contains("42"));assert!(c11::<41>(1).as_str().contains("41"));assert!(c11::<42>(1).as_str().contains("42"));assert!(c12::<41>(1).as_str().contains("41"));assert!(c12::<42>(1).as_str().contains("42"));assert!(c13::<41>(1).as_str().contains("41"));assert!(c13::<42>(1).as_str().contains("42"));assert!(c14::<41>(1).as_str().contains("41"));assert!(c14::<42>(1).as_str().contains("42"));assert!(c15::<41>(1).as_str().contains("41"));assert!(c15::<42>(1).as_str().contains("42"));assert!(c16::<41>(1).as_str().contains("41"));assert!(c16::<42>(1).as_str().contains("42"));assert!(c17::<41>(1).as_str().contains("41"));assert!(c17::<42>(1).as_str().contains("42"));assert!(c18::<41>(1).as_str().contains("41"));assert!(c18::<42>(1).as_str().contains("42"));assert!(c19::<41>(1).as_str().contains("41"));assert!(c19::<42>(1).as_str().contains("42"));assert!(c20::<41>(1).as_str().contains("41"));assert!(c20::<42>(1).as_str().contains("42"));assert!(c21::<41>(1).as_str().contains("41"));assert!(c21::<42>(1).as_str().contains("42"));assert!(c22::<41>(1).as_str().contains("41"));assert!(c22::<42>(1).as_str().contains("42"));assert!(c23::<41>(1).as_str().contains("41"));assert!(c23::<42>(1).as_str().contains("42"));assert!(c24::<41>(1).as_str().contains("41"));assert!(c24::<42>(1).as_str().contains("42"));assert!(c25::<41>(1).as_str().contains("41"));assert!(c25::<42>(1).as_str().contains("42"));assert!(c26::<41>(1).as_str().contains("41"));assert!(c26::<42>(1).as_str().contains("42"));assert!(c27::<41>(1).as_str().contains("41"));assert!(c27::<42>(1).as_str().contains("42"));assert!(c28::<41>(1).as_str().contains("41"));assert!(c28::<42>(1).as_str().contains("42"));assert!(c29::<41>(1).as_str().contains("41"));assert!(c29::<42>(1).as_str().contains("42"));assert!(c30::<41>(1).as_str().contains("41"));assert!(c30::<42>(1).as_str().contains("42"));assert!(c31::<41>(1).as_str().contains("41"));assert!(c31::<42>(1).as_str().contains("42"));}}
