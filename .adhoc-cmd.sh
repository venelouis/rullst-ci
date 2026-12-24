cargo build -q --release -p rullst-security --example zz_reach; X=target/release/examples/zz_reach
for r in 1 2; do for g in none waf rasp; do timeout 90 $X $g race-of-two 2>&1 | sort | uniq -c | sort -rn | head -8; done; done
