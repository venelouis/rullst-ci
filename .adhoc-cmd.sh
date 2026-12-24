nproc; lscpu | grep "Model name" || true
cargo build -q --release -p rullst-security --example zz_reach; X=target/release/examples/zz_reach
for g in rasp waf; do for w in alone http1-pipelined http2-silent http2-reset websocket tower-timeout tower-buffer race-of-two slow-request-log slow-request-log-that-posts-to-itself batch-4 batch-16 batch-32 test-client; do timeout 90 $X $g $w || echo "exit $?"; done; done
