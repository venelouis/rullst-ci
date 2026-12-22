extern crate rullst_core as rullst;
use rullst_macros::memoize;
struct M(Vec<(&'static str,u32)>); impl serde::Serialize for M{fn serialize<S:serde::Serializer>(&self,s:S)->Result<S::Ok,S::Error>{s.collect_map(self.0.iter().copied())}} #[memoize] fn f(m:&M)->String{format!("{:?}",m.0)} fn main(){let a=M(vec![("a",1),("b",2)]);let b=M(vec![("b",2),("a",1)]);assert!(f(&a)!=f(&b),"MAP ORDER SHARES");}
