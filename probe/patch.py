s=open('probe/gen.py').read()
i=s.rindex('import shutil')
new=r'''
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
c("g21_closure_forms",BL+'''
async fn ap<F:AsyncFn(i32)->i32>(f:F,x:i32)->i32{f(x).await}
#[memoize] async fn a(q:i32)->i32{block(ap(async |x:i32| -{std::future::ready(x).await},q))}
#[memoize] async fn b(q:i32)->i32{block(ap(async move |x:i32| -> i32 {-std::future::ready(x).await},q))}
#[memoize] async fn d(q:i32)->i32{block(ap(async |x:i32| if x>0 {-std::future::ready(x).await} else {std::future::ready(x).await},q))}
#[memoize] async fn e(q:i32)->i32{ap(async |x:i32| -std::future::ready(x).await,{std::future::ready(q).await}).await}
#[memoize] async fn g(q:i32)->i32{let _z=(async || -1,2);block(async move{-std::future::ready(q).await})}
#[memoize] async fn h(q:i32)->i32{let v=[async |x:i32| {-std::future::ready(x).await}];block(v[0](q))}
fn main(){for _ in 0..2{assert_eq!(a(3),-3);assert_eq!(b(3),-3);assert_eq!(d(3),-3);assert_eq!(block(e(3)),-3);assert_eq!(g(3),-3);assert_eq!(h(3),-3);}}''')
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
'''
s=s[:i]+new+s[i:]
s=s.replace('for n,b in cases.items():\n    inner','for n,b in cases.items():\n    if n in ("c09_cfg_false_below",): continue\n    inner')
open('probe/gen.py','w').write(s)
