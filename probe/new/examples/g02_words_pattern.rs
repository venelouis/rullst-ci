#![allow(warnings)]
extern crate rullst_core as rullst;
use rullst_macros::memoize;
use rullst_macros::html; use rullst::html::Markup; #[memoize] fn b0((a,b):(u32,u32))->Markup{html!{<p>The use {a} now</p>}}
#[memoize] fn b1((a,b):(u32,u32))->Markup{html!{<p>The type of {a} now</p>}}
#[memoize] fn b2((a,b):(u32,u32))->Markup{html!{<p>The mod {a} now</p>}}
#[memoize] fn b3((a,b):(u32,u32))->Markup{html!{<p>The fn name {a} now</p>}}
#[memoize] fn b4((a,b):(u32,u32))->Markup{html!{<p>The enum value {a} now</p>}}
#[memoize] fn b5((a,b):(u32,u32))->Markup{html!{<p>The struct field {a} now</p>}}
#[memoize] fn b6((a,b):(u32,u32))->Markup{html!{<p>The impl {a} now</p>}}
#[memoize] fn b7((a,b):(u32,u32))->Markup{html!{<p>The trait {a} now</p>}}
#[memoize] fn b8((a,b):(u32,u32))->Markup{html!{<p>The async {a} now</p>}}
#[memoize] fn b9((a,b):(u32,u32))->Markup{html!{<p>The async fn name {a} now</p>}}
#[memoize] fn b10((a,b):(u32,u32))->Markup{html!{<p>The async move {a} now</p>}}
#[memoize] fn b11((a,b):(u32,u32))->Markup{html!{<p>The const {a} now</p>}}
#[memoize] fn b12((a,b):(u32,u32))->Markup{html!{<p>The const X {a} now</p>}}
#[memoize] fn b13((a,b):(u32,u32))->Markup{html!{<p>The static {a} now</p>}}
#[memoize] fn b14((a,b):(u32,u32))->Markup{html!{<p>The static X {a} now</p>}}
#[memoize] fn b15((a,b):(u32,u32))->Markup{html!{<p>The union U {a} now</p>}}
#[memoize] fn b16((a,b):(u32,u32))->Markup{html!{<p>The extern {a} now</p>}}
#[memoize] fn b17((a,b):(u32,u32))->Markup{html!{<p>The unsafe {a} now</p>}}
#[memoize] fn b18((a,b):(u32,u32))->Markup{html!{<p>The macro_rules {a} now</p>}}
#[memoize] fn b19((a,b):(u32,u32))->Markup{html!{<p>The pub {a} now</p>}}
#[memoize] fn b20((a,b):(u32,u32))->Markup{html!{<p>The pub fn x {a} now</p>}}
#[memoize] fn b21((a,b):(u32,u32))->Markup{html!{<p>The crate {a} now</p>}}
#[memoize] fn b22((a,b):(u32,u32))->Markup{html!{<p>The where {a} now</p>}}
#[memoize] fn b23((a,b):(u32,u32))->Markup{html!{<p>The let x {a} now</p>}}
#[memoize] fn b24((a,b):(u32,u32))->Markup{html!{<p>The dyn {a} now</p>}}
#[memoize] fn b25((a,b):(u32,u32))->Markup{html!{<p>The move {a} now</p>}}
#[memoize] fn b26((a,b):(u32,u32))->Markup{html!{<p>The as {a} now</p>}}
#[memoize] fn b27((a,b):(u32,u32))->Markup{html!{<p>The in {a} now</p>}}
#[memoize] fn b28((a,b):(u32,u32))->Markup{html!{<p>The ref {a} now</p>}}
#[memoize] fn b29((a,b):(u32,u32))->Markup{html!{<p>The loop {a} now</p>}}
#[memoize] fn b30((a,b):(u32,u32))->Markup{html!{<p>The return {a} now</p>}}
#[memoize] fn b31((a,b):(u32,u32))->Markup{html!{<p>The mut {a} now</p>}}
fn main(){for _ in 0..2{assert!(b0((41,1)).as_str().contains("41"));assert!(b0((42,1)).as_str().contains("42"));assert!(b1((41,1)).as_str().contains("41"));assert!(b1((42,1)).as_str().contains("42"));assert!(b2((41,1)).as_str().contains("41"));assert!(b2((42,1)).as_str().contains("42"));assert!(b3((41,1)).as_str().contains("41"));assert!(b3((42,1)).as_str().contains("42"));assert!(b4((41,1)).as_str().contains("41"));assert!(b4((42,1)).as_str().contains("42"));assert!(b5((41,1)).as_str().contains("41"));assert!(b5((42,1)).as_str().contains("42"));assert!(b6((41,1)).as_str().contains("41"));assert!(b6((42,1)).as_str().contains("42"));assert!(b7((41,1)).as_str().contains("41"));assert!(b7((42,1)).as_str().contains("42"));assert!(b8((41,1)).as_str().contains("41"));assert!(b8((42,1)).as_str().contains("42"));assert!(b9((41,1)).as_str().contains("41"));assert!(b9((42,1)).as_str().contains("42"));assert!(b10((41,1)).as_str().contains("41"));assert!(b10((42,1)).as_str().contains("42"));assert!(b11((41,1)).as_str().contains("41"));assert!(b11((42,1)).as_str().contains("42"));assert!(b12((41,1)).as_str().contains("41"));assert!(b12((42,1)).as_str().contains("42"));assert!(b13((41,1)).as_str().contains("41"));assert!(b13((42,1)).as_str().contains("42"));assert!(b14((41,1)).as_str().contains("41"));assert!(b14((42,1)).as_str().contains("42"));assert!(b15((41,1)).as_str().contains("41"));assert!(b15((42,1)).as_str().contains("42"));assert!(b16((41,1)).as_str().contains("41"));assert!(b16((42,1)).as_str().contains("42"));assert!(b17((41,1)).as_str().contains("41"));assert!(b17((42,1)).as_str().contains("42"));assert!(b18((41,1)).as_str().contains("41"));assert!(b18((42,1)).as_str().contains("42"));assert!(b19((41,1)).as_str().contains("41"));assert!(b19((42,1)).as_str().contains("42"));assert!(b20((41,1)).as_str().contains("41"));assert!(b20((42,1)).as_str().contains("42"));assert!(b21((41,1)).as_str().contains("41"));assert!(b21((42,1)).as_str().contains("42"));assert!(b22((41,1)).as_str().contains("41"));assert!(b22((42,1)).as_str().contains("42"));assert!(b23((41,1)).as_str().contains("41"));assert!(b23((42,1)).as_str().contains("42"));assert!(b24((41,1)).as_str().contains("41"));assert!(b24((42,1)).as_str().contains("42"));assert!(b25((41,1)).as_str().contains("41"));assert!(b25((42,1)).as_str().contains("42"));assert!(b26((41,1)).as_str().contains("41"));assert!(b26((42,1)).as_str().contains("42"));assert!(b27((41,1)).as_str().contains("41"));assert!(b27((42,1)).as_str().contains("42"));assert!(b28((41,1)).as_str().contains("41"));assert!(b28((42,1)).as_str().contains("42"));assert!(b29((41,1)).as_str().contains("41"));assert!(b29((42,1)).as_str().contains("42"));assert!(b30((41,1)).as_str().contains("41"));assert!(b30((42,1)).as_str().contains("42"));assert!(b31((41,1)).as_str().contains("41"));assert!(b31((42,1)).as_str().contains("42"));}}
