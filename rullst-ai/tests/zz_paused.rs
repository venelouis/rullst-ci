use rullst_ai::ai::providers::openai::OpenAiProvider;
use rullst_ai::AiClient;
use std::time::Duration;
use tokio::time::{self, timeout};
#[tokio::test(start_paused = true)]
async fn paused() {
    let c = AiClient::new(OpenAiProvider::new("mock_key"));
    let l = Duration::from_secs(30);
    let long = "An ordinary sentence. ".repeat(200);
    println!("PAUSED ai small: {:?}", timeout(l, c.prompt("hello")).await.is_ok());
    println!("PAUSED ai timeout only: {:?}", timeout(l, c.prompt(&long)).await.is_ok());
    time::resume();
    println!("PAUSED ai after resume: {:?}", timeout(l, c.prompt(&long)).await.is_ok());
}
