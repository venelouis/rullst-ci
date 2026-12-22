extern crate rullst_core as rullst;
use rullst_macros::memoize;
struct M(Vec<(&'static str,u32)>); impl serde::Serialize for M{fn serialize<S:serde::Serializer>(&self,s:S)->Result<S::Ok,S::Error>{s.collect_map(self.0.iter().copied())}} #[memoize] fn f(m:&M)->u32{m.0.iter().map(|x|x.1).sum()} fn main(){assert_eq!(f(&M(vec![("a",1),("a",2)])),3);assert_eq!(f(&M(vec![("a",2)])),2,"DUP KEYS SHARE");}
