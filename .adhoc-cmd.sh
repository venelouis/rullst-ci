nproc; lscpu | grep "Model name" || true
cd zzq; bash gen.sh
echo "== the model finds the classic mistake"; (cargo run -q --release --features loom -- broken 2>&1 | grep -v "^warning\|^ *|\|^ *[0-9]* |" | grep -i "panicked\|deadlock\|FAILED\|ok \|assert\|waiting" | head -8) || true
echo "== loom, the real file"; timeout 2400 cargo run -q --release --features loom 2>e || { tail -n 20 e; }
echo "== shuttle, broken copy"; (cargo run -q --release --features shuttle -- 20000 broken 2>&1 | grep -i "deadlock\|panicked\|assert\|waiting\|passed" | cut -c1-300 | head -5) || true
echo "== shuttle, the real file"; timeout 3000 cargo run -q --release --features shuttle -- 300000 2>&1 | tail -n 5
