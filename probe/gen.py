import os,re,sys
cases={}
def c(n,body): cases[n]=body
c("c01_plain",'''#[memoize] pub fn f(a:i32,b:&str)->String{format!("{a}{b}")} fn main(){for _ in 0..2{assert_eq!(f(1,"x"),"1x");}}''')
c("c03_unused_self",'''struct S; impl S{ fn k()->u32{7} #[memoize] fn f(&self,a:u32)->u32{Self::k()+a} } fn main(){let _=S; for _ in 0..2{assert_eq!(S::f(1),8);}}''')
c("c04_async_no_await",'''#[memoize] async fn f(a:u32)->u32{a+1} fn main(){for _ in 0..2{assert_eq!(f(1),2);}}''')
c("c05_const",'''#[memoize] const fn f(a:u32)->u32{a+1} fn main(){for _ in 0..2{assert_eq!(f(1),2);}}''')
c("c06_extern",'''#[memoize] extern "C" fn f(a:u32)->u32{a+1} fn main(){for _ in 0..2{assert_eq!(f(1),2);}}''')
c("c07_unused_generic",'''#[memoize] fn f<T: Copy>(a:u32)->u32{a+1} fn main(){for _ in 0..2{assert_eq!(f(1),2);}}''')
c("c08_unnamed",'''#[memoize] fn f(_:u8,a:u32)->u32{a+1} fn main(){for _ in 0..2{assert_eq!(f(1),2);}}''')
c("c09_cfg_false_below",'''#[memoize] #[cfg(any())] fn f(a:u32)->u32{a+1} fn main(){assert_eq!(f(1),2);}''')
c("c10_must_use",'''#[memoize] #[must_use] fn f(a:u32)->u32{a+1} fn main(){f(1);assert_eq!(f(1),2);}''')
c("c11_deny_warnings_clean",'''#![deny(warnings,clippy::all)]
#[memoize] fn f(mut a:u32)->u32{a+=1;a} fn main(){for _ in 0..2{assert_eq!(f(1),2);}}''')
c("c12_impl_generic",'''use std::marker::PhantomData; struct S<T>(PhantomData<T>); impl<T> S<T>{#[memoize] fn f(a:u32)->String{format!("{a}{}",std::any::type_name::<T>())}} fn main(){let _=S::<u8>(PhantomData);for _ in 0..2{assert_eq!(S::<u8>::f(1),"1u8");assert_eq!(S::<u16>::f(1),"1u16");}}''')
c("c13_impl_lifetime",'''struct S<'a>(&'a str); impl<'a> S<'a>{#[memoize] fn f(x:&'a str)->String{S(x).0.to_uppercase()}} fn main(){for _ in 0..2{let s=String::from("ab");assert_eq!(S::f(&s),"AB");}}''')
c("c14_trait_default",'''trait K{const N:&'static str; #[memoize] fn f(a:u32)->String{format!("{a}{}",Self::N)}} struct A;struct B; impl K for A{const N:&'static str="a";} impl K for B{const N:&'static str="b";} fn main(){let _=(A,B);for _ in 0..2{assert_eq!(A::f(1),"1a");assert_eq!(B::f(1),"1b");}}''')
c("c15_recursive",'''#[memoize] fn f(n:u64)->u64{if n<2{n}else{f(n-1)+f(n-2)}} fn main(){for _ in 0..2{assert_eq!(f(80),23416728348467685);}}''')
c("c16_local_names",'''#[memoize] fn f(result:u32,arguments:u32,cached:u32,serialized:u32,cache_key:u32)->u32{result*10000+arguments*1000+cached*100+serialized*10+cache_key} fn main(){for _ in 0..2{assert_eq!(f(1,2,3,4,5),12345);}}''')
c("c17_raw",'''#[memoize] fn r#match(r#type:u32)->u32{r#type+1} fn main(){for _ in 0..2{assert_eq!(r#match(1),2);}}''')
c("c18_markup",'''use rullst::html::Markup; #[memoize] fn f(a:u32)->Markup{Markup::from_trusted(format!("<b>{a}</b>"))} fn main(){for _ in 0..2{assert_eq!(f(1).as_str(),"<b>1</b>");}}''')
c("c19_async_block_in_async",'''fn block<F:std::future::Future>(f:F)->F::Output{tokio::runtime::Builder::new_current_thread().build().unwrap().block_on(f)} #[memoize] async fn f(a:u32)->u32{block(async move{std::future::ready(a).await+1})} fn main(){for _ in 0..2{assert_eq!(f(1),2);}}''')
c("c20_own_join_in_async",'''macro_rules! join{($a:expr,$b:expr)=>{format!("{}{}",$a,$b)}} #[memoize] async fn f(a:u32)->String{join!(a,"x")} fn main(){for _ in 0..2{assert_eq!(f(1),"1x");}}''')
c("c22_nested_impl_self",'''struct S; impl S{#[memoize] fn f(&self,a:u32)->u32{struct L(u32); impl L{fn g(&self)->u32{self.0}} L(a).g()+1}} fn main(){let _=S;for _ in 0..2{assert_eq!(S::f(1),2);}}''')
c("c22b_nested_impl_const_generic_self",'''struct S; impl S{#[memoize] fn f(&self,a:u32)->u32{struct L<const N:u32>(u32); impl L<{1+1}>{fn g(&self)->u32{self.0}} L::<2>(a).g()+1}} fn main(){let _=S;for _ in 0..2{assert_eq!(S::f(1),2);}}''')
c("c23_async_closure_brace_pattern",'''struct P{x:u32} fn block<F:std::future::Future>(f:F)->F::Output{tokio::runtime::Builder::new_current_thread().build().unwrap().block_on(f)} #[memoize] async fn f(a:u32)->u32{let g=async |P{x}:P| std::future::ready(x).await+1; block(g(P{x:a}))} fn main(){for _ in 0..2{assert_eq!(f(1),2);}}''')
c("c24_macro_generated",'''macro_rules! mk{($($t:ident $n:ident),*)=>{$(struct $n; impl $n{#[memoize] fn f(a:u32)->String{format!("{a}{}",stringify!($t))}})*}} mk!(u8 A,u16 B); fn main(){let _=(A,B);for _ in 0..2{assert_eq!(A::f(1),"1u8");assert_eq!(B::f(1),"1u16");}}''')
c("c26_unsafe",'''#[memoize] unsafe fn f(a:u32)->u32{a+1} fn main(){assert_eq!(f(1),2);}''')
c("c27_where_impl_bound",'''use std::marker::PhantomData; struct S<T>(PhantomData<T>); impl<T> S<T>{#[memoize] fn f(a:u32)->u32 where T:Copy{a+1}} fn main(){let _=S::<u8>(PhantomData);assert_eq!(S::<String>::f(1),2);}''')
c("c28_inline_doc",'''/// doc
#[memoize] #[inline(never)] #[track_caller] fn f(a:u32)->u32{a+1} fn main(){for _ in 0..2{assert_eq!(f(1),2);}}''')
c("c30_target_feature",'''#[memoize] #[target_feature(enable="avx2")] fn f(a:u32)->u32{a+1} fn main(){assert_eq!(f(1),2);}''')
c("c31_deprecated",'''#[memoize] #[deprecated] fn f(a:u32)->u32{a+1} fn main(){assert_eq!(f(1),2);}''')
c("c34_macro_rules_self",'''struct S; impl S{#[memoize] fn f(&self,a:u32)->u32{macro_rules! m{(self)=>{1}} m!(self)+a}} fn main(){let _=S;for _ in 0..2{assert_eq!(S::f(1),2);}}''')
c("c35_unused_generic_reused_name",'''#[memoize] fn f<T>(a:u32)->u32{fn g<T>(t:T)->T{t} g(a)+1} fn main(){for _ in 0..2{assert_eq!(f(1),2);}}''')
c("c37_param_attr",'''#[memoize] fn f(#[allow(unused)] a:u32)->u32{2} fn main(){for _ in 0..2{assert_eq!(f(1),2);}}''')
c("c38_attr_args",'''#[memoize(ttl=60)] fn f(a:u32)->u32{a+1} fn main(){for _ in 0..2{assert_eq!(f(1),2);}}''')
c("c42_shapes",'''#[memoize] fn f(a:[u8;3],b:&[u8],c:Option<&str>,d:&mut u32)->String{*d+=1;format!("{a:?}{b:?}{c:?}{d}")} fn main(){for _ in 0..2{let mut d=1;assert_eq!(f([1;3],&[2],Some("x"),&mut d),"[1, 1, 1][2]Some(\\"x\\")2");}}''')
c("c44_impl_param",'''use serde::Serialize; #[memoize] fn f(a:impl Serialize+std::fmt::Display)->String{format!("{a}")} fn main(){for _ in 0..2{assert_eq!(f(1u8),"1");assert_eq!(f("1"),"1");}}''')
c("c44b_impl_param_same_json",'''use serde::Serialize; #[memoize] fn f(a:impl Serialize)->usize{std::mem::size_of_val(&a)} fn main(){for _ in 0..2{assert_eq!(f(1u8),1);assert_eq!(f(1u64),8);}}''')
c("c47_unused_lifetime",'''#[memoize] fn f<'a>(a:&str)->String{a.into()} fn main(){for _ in 0..2{assert_eq!(f("x"),"x");}}''')
c("c48_result_return",'''#[memoize] fn f(a:u32)->Result<u32,String>{if a==0{return Err("z".into())} let x:u32="5".parse::<u32>().map_err(|e|e.to_string())?; Ok(x+a)} fn main(){for _ in 0..2{assert_eq!(f(1),Ok(6));assert!(f(0).is_err());}}''')
c("c49_fn_ptr",'''#[memoize] fn f(a:u32)->u32{a+1} fn main(){let g:fn(u32)->u32=f;assert_eq!([1u32,2].map(g),[2,3]);std::thread::spawn(||f(1)).join().unwrap();}''')
c("c50_mut_unneeded",'''#[memoize] fn f(mut a:u32)->u32{a+1} fn main(){for _ in 0..2{assert_eq!(f(1),2);}}''')
c("c51_unsafe_no_mangle",'''#[memoize] #[unsafe(no_mangle)] fn probe_f(a:u32)->u32{a+1} #[memoize] #[cold] fn g(a:u32)->u32{a+2} fn main(){for _ in 0..2{assert_eq!(probe_f(1),2);assert_eq!(g(1),3);}}''')
c("c52_edition_let_self_import",'''mod a{pub fn h()->u32{1}} struct S; impl S{#[memoize] fn f(&self,x:u32)->u32{use crate::a::{self}; a::h()+x}} fn main(){let _=S;for _ in 0..2{assert_eq!(S::f(1),2);}}''')
c("c53_forbid_deprecated",'''#![deny(warnings)]
#[memoize] async fn f(a:u32)->u32{a+1} fn main(){assert_eq!(f(1),2);}''')
c("c54_async_fn_in_body",'''struct S; #[memoize] fn f(a:u32)->u32{ #[derive(serde::Serialize)] struct T{a:u32} let t=T{a}; t.a+1} fn main(){let _=S;for _ in 0..2{assert_eq!(f(1),2);}}''')
c("c55_inner_attr",'''#[memoize] fn f(a:u32)->u32{#![allow(unused)] let z=1; a+1} fn main(){for _ in 0..2{assert_eq!(f(1),2);}}''')
# new shapes
c("n01_destructured_inline_fmt",'''#[memoize] fn f((a,b):(i32,i32))->String{format!("{a}-{b}")} fn main(){for _ in 0..2{assert_eq!(f((1,2)),"1-2");}}''')
c("n02_const_generic_inline_fmt",'''#[memoize] fn f<const N:usize>(a:u32)->String{format!("{a}-{N}")} fn main(){for _ in 0..2{assert_eq!(f::<3>(1),"1-3");}}''')
c("n03_self_inline_fmt",'''struct S(u32); impl std::fmt::Display for S{fn fmt(&self,f:&mut std::fmt::Formatter)->std::fmt::Result{write!(f,"{}",self.0)}} impl S{#[memoize] fn f(&self)->String{format!("{self}")}} fn main(){assert_eq!(S(1).f(),"1");}''')
c("n04_partial_inline_fmt",'''#[memoize] fn f((a,b):(i32,i32))->String{let c=a; format!("{c}-{b}")} fn main(){for _ in 0..2{assert_eq!(f((1,2)),"1-2");assert_eq!(f((1,3)),"1-3");}}''')
c("n05_patterns",'''use serde::Serialize; #[derive(Serialize,Clone,Copy)] struct P{x:u32,y:u32} #[memoize] fn f(ref r:u32,w@(a,_):(u32,u32),&k:&u32,P{x:px,..}:P,[h,t@..]:[u32;3])->String{format!("{}{}{}{}{}{}{:?}",r,w.1,a,k,px,h,t)} fn main(){let p=P{x:5,y:1};let _=p.y;for _ in 0..2{assert_eq!(f(1,(2,3),&4,p,[6,7,8]),"132456[7, 8]");}}''')
c("n06_float_roundtrip",'''#[memoize] fn f(b:u64)->f64{f64::from_bits(b)} fn main(){let mut s=88172645463325252u64;let(mut bad,mut n)=(0,0);let mut ex=0.0;for _ in 0..200000{s^=s<<13;s^=s>>7;s^=s<<17;let v=f64::from_bits(s);if !v.is_finite(){continue} n+=1;let a=f(s);let b=f(s);if a.to_bits()!=b.to_bits(){bad+=1;ex=a;}} println!("FLOAT bad {bad} of {n}, e.g. {ex:e}");let mut c=0;for i in 1..100000u64{let v=(i as f64)/7.0;f(v.to_bits());if f(v.to_bits())!=v{c+=1}} println!("FLOAT i/7 bad {c} of 100000");}''')
c("n07_hr_types",'''use std::marker::PhantomData as P;struct S<T:?Sized>(P<T>);impl<T:?Sized>S<T>{#[memoize] fn f()->String{std::any::type_name::<T>().to_string()} fn g()->String{std::any::type_name::<T>().to_string()}} macro_rules! ck{($($t:ty),*)=>{$(assert_eq!(S::<$t>::f(),S::<$t>::g());)*}} fn main(){let _=S::<u8>(P);for _ in 0..2{ck!(fn(&u8),fn(&'static u8),for<'a> fn(&'a u8)->&'a u8,fn(&'static u8)->&'static u8,dyn Fn(&u8),dyn Send,dyn Send+Sync,str,[u8],[u8;3],&'static str,(u8,),u8);}}''')
c("n08_async_generic",'''use serde::Serialize;#[memoize] async fn f<T:Serialize+Sync+Send,const N:usize>(a:&T)->usize where T:Copy{tokio::task::yield_now().await;std::mem::size_of_val(a)*N} #[tokio::main(flavor="current_thread")] async fn main(){for _ in 0..2{assert_eq!(f::<_,1>(&1u8).await,1);assert_eq!(f::<_,2>(&1u8).await,2);assert_eq!(f::<_,1>(&1u64).await,8);}}''')
c("n09_param_cfg",'''#[memoize] fn f(#[cfg(any())] b:u8,a:u32)->u32{a+1} fn main(){for _ in 0..2{assert_eq!(f(1),2);}}''')
c("n10_serde_skip_arg",'''use serde::Serialize;#[derive(Serialize)] struct U{id:u32,#[serde(skip)] admin:bool} #[memoize] fn f(u:&U)->bool{let _=u.id;u.admin} fn main(){assert!(f(&U{id:1,admin:true}));assert!(!f(&U{id:1,admin:false}),"SHARED ENTRY");}''')
c("n11_const_shadow",'''const N:usize=9; #[memoize] fn f<const N:usize>(a:u32)->String{format!("{a}-{N}")} fn main(){for _ in 0..2{assert_eq!(f::<3>(1),"1-3");}}''')
c("n12_unsafe_async_self_ty",'''#[derive(serde::Serialize)] struct S{a:u32,b:u32} impl S{#[memoize] unsafe fn f(Self{a,b}:Self)->u32{a+b} #[memoize] async fn g(s:&Self)->u32{std::future::ready(s.a).await}} #[tokio::main(flavor="current_thread")] async fn main(){for _ in 0..2{assert_eq!(unsafe{S::f(S{a:1,b:2})},3);assert_eq!(S::g(&S{a:4,b:0}).await,4);}}''')
c("n13_tracing_like_second_attr",'''#[memoize] #[tokio::main(flavor="current_thread")] async fn f(a:u32)->u32{std::future::ready(a).await+1} fn main(){for _ in 0..2{assert_eq!(f(1),2);}}''')

H="use rullst::html::Markup; use rullst::html; "
c("d01_use_element",'use rullst_macros::html; #[memoize] fn f((a,b):(String,String))->rullst::html::Markup{html!{<svg><use href={a}/></svg>}} fn main(){for _ in 0..2{assert!(f(("x".into(),"y".into())).as_str().contains("x"));}}')
c("d02_use_text_await",'use rullst_macros::html; #[memoize] async fn f(a:u32)->rullst::html::Markup{html!{<p>Please use {std::future::ready(a).await} now</p>}} #[tokio::main(flavor="current_thread")] async fn main(){for _ in 0..2{assert!(f(1).await.as_str().contains("1"));}}')
c("d02b_text_await_control",'use rullst_macros::html; #[memoize] async fn f(a:u32)->rullst::html::Markup{html!{<p>Please take {std::future::ready(a).await} now</p>}} #[tokio::main(flavor="current_thread")] async fn main(){for _ in 0..2{assert!(f(1).await.as_str().contains("1"));}}')
c("d04_tokio_main_no_await",'#[memoize] #[tokio::main(flavor="current_thread")] async fn f(a:u32)->u32{a+1} fn main(){for _ in 0..2{assert_eq!(f(1),2);}}')
c("d05_double",'#[memoize] #[memoize] fn f(a:u32)->u32{a+1} fn main(){for _ in 0..2{assert_eq!(f(1),2);}}')
c("d06_expect",'#[memoize] #[expect(unused_variables)] fn f(a:u32,b:u32)->u32{let c=a;c+1} fn main(){for _ in 0..2{assert_eq!(f(1,2),2);}}')
c("d08_dup_map_arg",'struct M(Vec<(&\'static str,u32)>); impl serde::Serialize for M{fn serialize<S:serde::Serializer>(&self,s:S)->Result<S::Ok,S::Error>{s.collect_map(self.0.iter().copied())}} #[memoize] fn f(m:&M)->u32{m.0.iter().map(|x|x.1).sum()} fn main(){assert_eq!(f(&M(vec![("a",1),("a",2)])),3);assert_eq!(f(&M(vec![("a",2)])),2,"DUP KEYS SHARE");}')
c("d09_map_order_arg",'struct M(Vec<(&\'static str,u32)>); impl serde::Serialize for M{fn serialize<S:serde::Serializer>(&self,s:S)->Result<S::Ok,S::Error>{s.collect_map(self.0.iter().copied())}} #[memoize] fn f(m:&M)->String{format!("{:?}",m.0)} fn main(){let a=M(vec![("a",1),("b",2)]);let b=M(vec![("b",2),("a",1)]);assert!(f(&a)!=f(&b),"MAP ORDER SHARES");}')
F="""#[memoize] fn f1((a,b):(i32,i32))->String{format!(r#"{a}|{b:>4}"#)}
#[memoize] fn f2((a,b):(i32,i32))->String{format!("\\u{7b}a}-{}",1)}
#[memoize] fn f3((w,p):(usize,usize),x:f64)->String{format!("{x:w$.p$}")}
#[memoize] fn f4((a,b):(i32,i32))->String{format!("{x}{0}{0}",b,x=a)}
#[memoize] fn f5((a,b):(i32,i32))->String{vec![format!("{{a}}{a}"),format_args!("{b}").to_string()].concat()}
#[memoize] fn f6((a,b):(i32,i32))->String{format!(concat!("{","}","{x}"),a,x=b)}
static ga:i32=7;
#[memoize] fn f7(q:i32)->String{format!("{{q}}{ga}{q}")}
macro_rules! own{($($t:tt)*)=>{format!($($t)*)}}
#[memoize] fn f8<const N:usize>((c,b):(i32,i32))->String{own!("{c}{b}{N}")}
#[memoize] fn f9((c,b):(i32,i32))->String{let c=c+1; {let b=b*2; own!("{c}{b}")}}
"""
c("d11_formats","#![allow(warnings)]\n"+F.replace("\\\\","\\")+"""fn main(){for _ in 0..2{for (x,y) in [(1,2),(2,1),(1,3)]{
assert_eq!(f1((x,y)),format!("{x}|{y:>4}"));assert_eq!(f2((x,y)),format!("{x}-1"));assert_eq!(f3((x as usize+6,y as usize),1.23456),format!("{:1$.2$}",1.23456,x as usize+6,y as usize));
assert_eq!(f4((x,y)),format!("{x}{y}{y}"));assert_eq!(f5((x,y)),format!("{{a}}{x}{y}"));assert_eq!(f6((x,y)),format!("{x}{y}"));assert_eq!(f7(x),format!("{{q}}7{x}"));
assert_eq!(f8::<3>((x,y)),format!("{x}{y}3"));assert_eq!(f8::<4>((x,y)),format!("{x}{y}4"));assert_eq!(f9((x,y)),format!("{}{}",x+1,y*2));}}}""")
c("d12_const_shadow_macro",'const N:usize=9; macro_rules! own{($n:ident)=>{$n}} #[memoize] fn f<const N:usize>(a:usize)->usize{own!(N)+a} fn main(){for _ in 0..2{assert_eq!(f::<3>(1),4);assert_eq!(f::<4>(1),5);}let _=N;}')
c("d13_imported_join",'use tokio::join; #[memoize] async fn f(a:u32)->u32{let (x,y)=join!(std::future::ready(a),std::future::ready(1));x+y} #[tokio::main(flavor="current_thread")] async fn main(){for _ in 0..2{assert_eq!(f(1).await,2);}}')
c("d17_strict_lints",'#![deny(warnings,missing_docs,unreachable_pub,unused_qualifications,clippy::all)]\n#![forbid(unsafe_code)]\n//! x\n/// doc\n#[memoize] pub fn f(a:u32)->u32{let b=a;b+1} fn main(){for _ in 0..2{assert_eq!(f(1),2);}}')
c("d21_generic_output",'use serde::{Serialize,de::DeserializeOwned};struct G<T>(T);impl<T:Serialize+DeserializeOwned+Default+std::fmt::Debug> G<T>{#[memoize] fn f(a:u32)->Option<T>{let _=a;Some(T::default())}} fn main(){let _=G(1);for _ in 0..2{assert_eq!(G::<String>::f(1),Some(String::new()));assert_eq!(G::<u8>::f(1),Some(0));}}')
c("d22_cow",'use std::borrow::Cow;#[memoize] fn f(a:&str)->Cow<\'_,str>{Cow::Owned(a.to_uppercase())} fn main(){for _ in 0..2{assert_eq!(f("a"),"A");}}')
c("d23_hashmap_arg",'use std::collections::HashMap;use std::sync::atomic::{AtomicU32,Ordering::SeqCst};static C:AtomicU32=AtomicU32::new(0);#[memoize] fn f(m:&HashMap<u32,u32>)->u32{C.fetch_add(1,SeqCst);m.len() as u32} fn main(){for _ in 0..20{f(&(0..20).map(|i|(i,i)).collect());}println!("HASHMAP runs {} of 20",C.load(SeqCst));}')
c("d24_unsafe_ptr_and_block",'#[memoize] unsafe fn f(a:u32)->u32{a+1} fn main(){for _ in 0..2{assert_eq!(unsafe{f(1)},2);}}')
c("e01_hashmap_result",open("probe/hm.rs").read())
c("e02_cfg_target_feature",'#[memoize] #[cfg(target_feature="avx512f")] fn f(a:u32)->u32{a+100} #[memoize] #[cfg(not(target_feature="avx512f"))] fn f(a:u32)->u32{a+1} fn main(){for _ in 0..2{assert_eq!(f(1),2);}}')
c("e03_self_ignored_outside",'macro_rules! m{($($t:tt)*)=>{1}} struct S; impl S{#[memoize] fn f(&self,a:u32)->u32{m!(self)+a}} fn main(){let _=S;for _ in 0..2{assert_eq!(S::f(1),2);}}')
c("e04_where_generic_ctx",'struct S<T>(T); impl<T> S<T>{#[memoize] fn f(a:u32)->u32 where T:Copy{a+1} fn g(a:u32)->u32{Self::f(a)}} fn main(){let _=S(1);for _ in 0..2{assert_eq!(S::<u8>::g(1),2);}}')
c("e05_unsafe_trait_impl",'trait K{unsafe fn f(a:u32)->u32;} struct S; impl K for S{#[memoize] unsafe fn f(a:u32)->u32{a+1}} fn main(){let _=S;for _ in 0..2{assert_eq!(unsafe{S::f(1)},2);}}')
c("d10_floats",open("probe/floats.rs").read())

HM='use rullst_macros::html; use rullst::html::Markup; '
TK='#[tokio::main(flavor="current_thread")] async fn main()'
# many words in one program: await, destructured, const generic, self refused separately
W=["use","type of","mod","fn name","enum value","struct field","impl","trait","async","async fn name","async move","const","const X","static","static X","union U","extern","unsafe","macro_rules","pub","pub fn x","crate","where","let x","dyn","move","as","in","ref","loop","return","mut"]
fa="";fb="";fc="";m="";mb="";mc=""
for k,w in enumerate(W):
  fa+='#[memoize] async fn a%d(a:u32)->Markup{html!{<p>The %s {std::future::ready(a).await} now</p>}}\n'%(k,w)
  m+='assert_eq!(a%d(41).await.as_str(),"<p>The %s 41 now</p>");'%(k,w)
  fb+='#[memoize] fn b%d((a,b):(u32,u32))->Markup{html!{<p>The %s {a} now</p>}}\n'%(k,w); mb+='assert!(b%d((41,1)).as_str().contains("41"));assert!(b%d((42,1)).as_str().contains("42"));'%(k,k)
  fc+='#[memoize] fn c%d<const N:usize>(q:u32)->Markup{html!{<p>The %s {N} now</p>}}\n'%(k,w); mc+='assert!(c%d::<41>(1).as_str().contains("41"));assert!(c%d::<42>(1).as_str().contains("42"));'%(k,k)
c("g01_words_await","#![allow(warnings)]\n"+HM+fa+TK+"{for _ in 0..2{"+m+"}}")
c("g02_words_pattern","#![allow(warnings)]\n"+HM+fb+"fn main(){for _ in 0..2{"+mb+"}}")
c("g03_words_generic","#![allow(warnings)]\n"+HM+fc+"fn main(){for _ in 0..2{"+mc+"}}")
c("g04_svg_elems",HM+'#[memoize] fn f((a,b):(String,u32))->Markup{html!{<svg><use href={a}/></svg>}} #[memoize] async fn g(a:u32)->Markup{html!{<div>@if a>0 {<p>use {std::future::ready(a).await}</p>} else {<p>no</p>}</div>}} '+TK+'{for _ in 0..2{assert!(f(("x".into(),1)).as_str().contains("x"));assert!(g(5).await.as_str().contains("5"));}}')
S='struct S{x:u32} '
# nested items, unused self / async without await / unused generic: 13.0 compiled these
IT={"fn":"fn i(x:u32)->u32{x} ","struct_impl":"struct L(u32); impl L{fn g(&self)->u32{self.0}} ","enum":"enum E{A(u32)} impl E{fn g(self)->u32{let E::A(x)=self;x}} ","trait":"trait R{fn g(&self)->u32{let _=self;1}} impl R for u8{} ","mod":"mod m{pub struct L(pub u32); impl L{pub fn g(&self)->u32{self.0}}} ","async_fn":"async fn i(x:u32)->u32{std::future::ready(x).await} ","const_block":"struct L(u32); const _:()={impl L{fn g(&self)->u32{self.0}}}; ","unsafe_impl":"struct L(u32); unsafe trait T{fn g(&self)->u32;} unsafe impl T for L{fn g(&self)->u32{self.0}} ","extern_fn":"extern \"C\" fn i(x:u32)->u32{x} struct L(u32); impl L{pub(crate) async fn g(&self)->u32{std::future::ready(self.0).await}} ","union":"#[derive(Clone,Copy)] union U{a:u32} impl U{fn g(&self)->u32{unsafe{self.a}}} ","static":"static X:u32=1; const fn k(x:u32)->u32{x} ","use":"use std::fmt::{self,Write}; let mut z=String::new(); let _:fmt::Result=write!(z,\"a\"); ","type":"type A<T>=Vec<T>; let _:A<u8>=vec![]; "}
for n,it in IT.items():
  c("g10_item_"+n,"#![allow(warnings)]\n"+S+'impl S{#[memoize] fn f(&self,a:u32)->u32{'+it+'a+1} #[memoize] async fn h(&self,a:u32)->u32{'+it+'a+2}} #[memoize] async fn g(a:u32)->u32{'+it+'a+1} fn main(){for _ in 0..2{assert_eq!(S::f(1),2);assert_eq!(S::h(1),3);assert_eq!(g(1),2);}}')
BL='fn block<F:std::future::Future>(f:F)->F::Output{tokio::runtime::Builder::new_current_thread().build().unwrap().block_on(f)} '
c("g20_minus_closure",BL+'#[memoize] async fn f(a:i32)->i32{let g=async |x:i32| -std::future::ready(x).await; block(g(a))} #[memoize] async fn h(a:i32)->i32{let g=async |x:i32| -std::future::ready(x).await; g(a).await-1} fn main(){for _ in 0..2{assert_eq!(f(3),-3);assert_eq!(block(h(3)),-4);}}')
c("g21_closure_forms",BL+"""
async fn ap<F:AsyncFn(i32)->i32>(f:F,x:i32)->i32{f(x).await}
#[memoize] async fn a(q:i32)->i32{block(ap(async |x:i32| -{std::future::ready(x).await},q))}
#[memoize] async fn b(q:i32)->i32{block(ap(async move |x:i32| -> i32 {-std::future::ready(x).await},q))}
#[memoize] async fn d(q:i32)->i32{block(ap(async |x:i32| if x>0 {-std::future::ready(x).await} else {std::future::ready(x).await},q))}
#[memoize] async fn e(q:i32)->i32{ap(async |x:i32| -std::future::ready(x).await,{std::future::ready(q).await}).await}
#[memoize] async fn g(q:i32)->i32{let _z=(async || -1,2);block(async move{-std::future::ready(q).await})}
#[memoize] async fn h(q:i32)->i32{let v=[async |x:i32| {-std::future::ready(x).await}];block(v[0](q))}
fn main(){for _ in 0..2{assert_eq!(a(3),-3);assert_eq!(b(3),-3);assert_eq!(d(3),-3);assert_eq!(block(e(3)),-3);assert_eq!(g(3),-3);assert_eq!(h(3),-3);}}""")
c("g22_closure_generic_comma",BL+'async fn two<A,B>(x:i32)->i32{x} #[memoize] async fn f(q:i32)->i32{let g=async |x:i32| two::<u8,u8>(x).await; block(g(q))} fn main(){for _ in 0..2{assert_eq!(f(3),3);}}')
c("g30_html_async_block_in_code",HM+BL+'#[memoize] async fn f(a:u32)->Markup{html!{<p>{block(async move{std::future::ready(a).await})}</p>}} fn main(){for _ in 0..2{assert!(f(3).as_str().contains("3"));}}')
c("g31_html_async_closure_in_code",HM+BL+'#[memoize] async fn f(a:u32)->Markup{html!{<p>{block((async |x:u32| std::future::ready(x).await)(a))}</p>}} fn main(){for _ in 0..2{assert!(f(3).as_str().contains("3"));}}')
c("g32_html_async_block_sync_fn",HM+BL+'#[memoize] fn f(a:u32)->Markup{html!{<p>{block(async move{std::future::ready(a).await})}</p>}} fn main(){for _ in 0..2{assert!(f(3).as_str().contains("3"));}}')
c("g33_items_in_evaluated_macro",S+'impl S{#[memoize] fn f(&self,a:u32)->String{format!("{}",{struct L(u32);impl L{fn g(&self)->u32{self.0}} L(a).g()})}} fn main(){let _=S{x:1}.x;for _ in 0..2{assert_eq!(S::f(1),"1");}}')
c("g34_generic_named_in_macro",'#[memoize] fn f<T>(a:u32)->Vec<u32>{vec![{fn g<T>(t:T)->T{t} g(a)}]} fn main(){for _ in 0..2{assert_eq!(f(1),[1]);}}')
c("g35_const_reuses_generic",'#[memoize] fn f<const N:u32>(a:u32)->u32{const N:u32=3;N+a} fn main(){for _ in 0..2{assert_eq!(f(1),4);}}')
c("g36_html_plain_words_sync",HM+'#[memoize] async fn f(a:u32)->Markup{html!{<p>An async use of await-free text {a}</p>}} #[memoize] fn g(a:u32)->Markup{html!{<p>Please await {a}</p>}} fn main(){for _ in 0..2{assert!(g(3).as_str().contains("3"));let _=f(3);}}')
# must be refused: every one uses self
R={"r01":'html!{<p>The use {self.x}</p>}.into_string()',"r02":'format!("{self}")',"r03":'let y=self; y.x.to_string()',"r04":'use std::fmt::{self}; let _:Option<fmt::Error>=None; self.x.to_string()',"r05":'struct L; impl L{fn g(&self){let _=self;}} self.x.to_string()',"r06":'(|| self.x)().to_string()',"r07":'own!(self.x).to_string()',"r08":'std::format!("{}",own!(self.x))',"r09":'format!("{0}{s}",1,s=self.x)',"r10":'html!{<svg><use href={self.x.to_string()}/></svg>}.into_string()',"r11":'tracing_like!("{}",self.x)',"r12":'let S{x}=self; x.to_string()',"r13":'fn i(s:&S)->u32{s.x} i(self).to_string()',"r14":'match self{S{x}=>x.to_string()}',"r15":'Self::name(self)',"r16":'const _:()=(); type A=u8; self.x.to_string()',"r17":'html!{<p>@if true {<b>The type of {self.x}</b>}</p>}.into_string()',"r18":'nested!{use self.x}',"r19":'format!("{self:?}")',"r20":'unsafe{self.x.to_string()}'}
for n,b in R.items():
  c("z"+n,"#![allow(warnings)]\n"+HM+'macro_rules! own{($e:expr)=>{$e}} macro_rules! tracing_like{($($t:tt)*)=>{format!($($t)*)}} macro_rules! nested{(use $($t:tt)*)=>{($($t)*).to_string()}} #[derive(Debug)] struct S{x:u32} impl std::fmt::Display for S{fn fmt(&self,f:&mut std::fmt::Formatter)->std::fmt::Result{write!(f,"{}",self.x)}} impl S{fn name(&self)->String{self.x.to_string()} #[memoize] fn f(&self)->String{'+b+'}} fn main(){let (a,b)=(S{x:1}.f(),S{x:2}.f());assert!(a!=b,"SHARED BETWEEN SELVES");}')
import shutil
for v in("old","new"):
  shutil.rmtree(f"probe/{v}/examples",ignore_errors=True); os.makedirs(f"probe/{v}/examples")
  dep='"=13.0.0"' if v=="old" else '{ path = "../../rullst-%s" }'
  core=dep if v=="old" else dep%"core"; mac=dep if v=="old" else dep%"macros"
  open(f"probe/{v}/Cargo.toml","w").write(f'''[package]
name = "p{v}"
version = "0.0.0"
edition = "2024"
[workspace]
[dependencies]
rullst-core = {core}
rullst-macros = {mac}
serde = {{ version = "1", features = ["derive"] }}
serde_json = "1"
tokio = {{ version = "1", features = ["full"] }}
[features]
ap = ["serde_json/arbitrary_precision"]
fr = ["serde_json/float_roundtrip"]
po = ["serde_json/preserve_order"]
''')
  os.makedirs(f"probe/{v}/src",exist_ok=True); open(f"probe/{v}/src/lib.rs","w").write("")
  shutil.copy("probe/bench.rs",f"probe/{v}/examples/zbench.rs")
  for n,b in cases.items():
    if n in ("c09_cfg_false_below",): continue
    inner="".join(l+"\n" for l in b.split("\n") if l.startswith("#![") or l.startswith("//!")); rest="\n".join(l for l in b.split("\n") if not(l.startswith("#![") or l.startswith("//!")))
    open(f"probe/{v}/examples/{n}.rs","w").write(inner+f"extern crate rullst_core as rullst;\nuse rullst_macros::memoize;\n{rest}\n")
shutil.copy("probe/alt.rs","probe/new/examples/zalt.rs")
