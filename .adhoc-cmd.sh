nproc; lscpu | grep "Model name" || true
ulimit -u; id -u
cargo build -q --release -p rullst-core --example zz_q; Q=target/release/examples/zz_q
for p in 1 2 4; do $Q stress $p 40 0; $Q stress $p 40 1; $Q edge $p 300000; done
echo "-- one CPU"; for p in 1 2 4; do WORKERS=1 taskset -c 0 $Q stress $p 30 0; WORKERS=2 taskset -c 0 $Q stress $p 30 1; WORKERS=1 taskset -c 0 $Q edge $p 100000; done
echo "-- two CPUs"; for p in 1 2 4; do WORKERS=2 taskset -c 0,1 $Q stress $p 30 0; WORKERS=2 taskset -c 0,1 $Q stress $p 30 1; done
echo "-- more threads than CPUs"; WORKERS=16 $Q stress 16 40 0; WORKERS=16 $Q stress 16 40 1
$Q runtimes; $Q bomb
for l in 0.5 0.9 1.0 1.2; do $Q held 4 $l 10; done; WORKERS=1 $Q held 4 0.9 10 || true
