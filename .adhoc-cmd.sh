set +e +o pipefail
ulimit -n; sysctl net.core.somaxconn net.ipv4.tcp_abort_on_overflow
cargo build -q --release -p rullst-security --example zz_reach; X=target/release/examples/zz_reach
n() { awk '/^TcpExt/ {if(!h){split($0,k);h=1}else{split($0,v);for(i in k)if(k[i]~/Overflow|ListenDrops|AbortOn|TCPAbort|Pressure|Backlog|Prune|RcvQDrop/)print k[i]"="v[i]}}' /proc/net/netstat | sort; }
for r in 1 2; do for w in plain race-of-two; do for g in none slow waf rasp; do echo "== $g $w"; n > b1; RUST_LOG=axum=trace,hyper=off timeout 90 $X $g $w > o 2>&1; grep -v " accepted" o | sed 's/127.0.0.1:[0-9]*/ADDR/' | sort | uniq -c | sort -rn | cut -c1-230 | head -8; n > a1; diff b1 a1 | grep '^[<>]' | tr '\n' ' '; echo; done; done; done
