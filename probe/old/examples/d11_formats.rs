#![allow(warnings)]
extern crate rullst_core as rullst;
use rullst_macros::memoize;
#[memoize] fn f1((a,b):(i32,i32))->String{format!(r#"{a}|{b:>4}"#)}
#[memoize] fn f2((a,b):(i32,i32))->String{format!("\u{7b}a}-{}",1)}
#[memoize] fn f3((w,p):(usize,usize),x:f64)->String{format!("{x:w$.p$}")}
#[memoize] fn f4((a,b):(i32,i32))->String{format!("{x}{0}{0}",b,x=a)}
#[memoize] fn f5((a,b):(i32,i32))->String{vec![format!("{{a}}{a}"),format_args!("{b}").to_string()].concat()}
#[memoize] fn f6((a,b):(i32,i32))->String{format!(concat!("{","}","{x}"),a,x=b)}
static ga:i32=7;
#[memoize] fn f7(q:i32)->String{format!("{{q}}{ga}{q}")}
macro_rules! own{($($t:tt)*)=>{format!($($t)*)}}
#[memoize] fn f8<const N:usize>((c,b):(i32,i32))->String{own!("{c}{b}{N}")}
#[memoize] fn f9((c,b):(i32,i32))->String{let c=c+1; {let b=b*2; own!("{c}{b}")}}
fn main(){for _ in 0..2{for (x,y) in [(1,2),(2,1),(1,3)]{
assert_eq!(f1((x,y)),format!("{x}|{y:>4}"));assert_eq!(f2((x,y)),format!("{x}-1"));assert_eq!(f3((x as usize+6,y as usize),1.23456),format!("{:1$.2$}",1.23456,x as usize+6,y as usize));
assert_eq!(f4((x,y)),format!("{x}{y}{y}"));assert_eq!(f5((x,y)),format!("{{a}}{x}{y}"));assert_eq!(f6((x,y)),format!("{x}{y}"));assert_eq!(f7(x),format!("{{q}}7{x}"));
assert_eq!(f8::<3>((x,y)),format!("{x}{y}3"));assert_eq!(f8::<4>((x,y)),format!("{x}{y}4"));assert_eq!(f9((x,y)),format!("{}{}",x+1,y*2));}}}
