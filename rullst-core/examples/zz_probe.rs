use rullst_core::{Router, Server};
#[tokio::main]
async fn main() {
    let r = tokio::time::timeout(std::time::Duration::from_secs(3), Server::new(Router::new()).run(38999)).await;
    match r { Err(_) => eprintln!("PROBE served 3s"), Ok(v) => eprintln!("PROBE ended {:?}", v.map_err(|e| e.to_string())) }
}
