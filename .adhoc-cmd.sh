nproc; lscpu | grep "Model name" || true
cd zzq; bash gen.sh
cargo run -q --release --features loom -- broken 2>/dev/null
timeout 2400 cargo run -q --release --features loom 2>/dev/null
cargo run -q --release --features shuttle -- 2000 broken 2>&1 | grep -v "^ \|^$" | cut -c1-200 | head -8 || true
timeout 2400 cargo run -q --release --features shuttle -- 400000 2>&1 | tail -5
