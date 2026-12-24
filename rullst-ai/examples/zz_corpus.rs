use async_trait::async_trait;
use rullst_ai::*;
use std::hash::{DefaultHasher, Hash, Hasher};
struct Echo;
#[async_trait]
impl AiProvider for Echo {
    async fn prompt(&self, t: &str) -> Result<String, AiError> {
        Ok(t.into())
    }
    async fn chat(&self, m: &[Message]) -> Result<String, AiError> {
        Ok(format!("{m:?}"))
    }
    async fn embed(&self, _: &str) -> Result<Vec<f32>, AiError> {
        Ok(vec![])
    }
}
fn h(r: Result<String, AiError>) -> String {
    match r {
        Ok(t) => {
            let mut h = DefaultHasher::new();
            t.hash(&mut h);
            format!("{:x}", h.finish())
        }
        Err(e) => e.to_string(),
    }
}
#[tokio::main]
async fn main() {
    let c = AiClient::new(FallbackProvider::new(vec![std::sync::Arc::new(Echo)]));
    let mut last: Vec<String> = vec![];
    for l in std::io::stdin().lines() {
        let p = l.unwrap();
        let Ok(t) = std::fs::read_to_string(&p) else {
            continue;
        };
        if t.len() > 1 << 20 {
            continue;
        }
        let single = h(c.prompt(&t).await);
        last.push(t.clone());
        if last.len() > 6 {
            last.remove(0);
        }
        let mut b = c.chat().system("Be brief.");
        for (i, m) in last.iter().enumerate() {
            b = b.message(
                if i % 2 == 0 {
                    Message::user(m.as_str())
                } else {
                    Message::assistant(m.as_str())
                }
                .stored(),
            );
        }
        println!(
            "{p} {} {single} {}",
            t.len(),
            h(b.user("next").send().await)
        );
    }
}
