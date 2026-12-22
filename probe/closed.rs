extern crate rullst_core as rullst;
fn main() {
    let rt = tokio::runtime::Runtime::new().unwrap();
    let r = rt.block_on(rullst::server::Server::new(rullst::Router::new()).run(3999));
    std::fs::write("closed.result", format!("{r:?}")).unwrap();
}
