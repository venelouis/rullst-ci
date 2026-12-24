ulimit -n; sysctl net.core.somaxconn net.ipv4.tcp_abort_on_overflow net.ipv4.tcp_mem net.ipv4.tcp_max_orphans
cargo build -q --release -p rullst-security --example zz_reach; X=target/release/examples/zz_reach
n() { awk '/^TcpExt/ {if(!h){split($0,k);h=1}else{split($0,v);for(i in k)if(k[i]~/Overflow|ListenDrops|AbortOn|TCPAbort|Pressure|OutOfWindow/)printf "%s=%s ",k[i],v[i];print""}}' /proc/net/netstat; }
for w in plain race-of-two; do for g in none slow waf rasp; do echo "== $g $w"; b=$(n); RUST_LOG=axum=trace,hyper=off timeout 90 $X $g $w 2>&1 | sort | uniq -c | sort -rn | cut -c1-220 | head -9; echo "$b" > b; n > a; tr ' ' '\n' < b > b1; tr ' ' '\n' < a > a1; diff b1 a1 | grep '^[<>]' | tr '\n' ' '; echo; done; done
