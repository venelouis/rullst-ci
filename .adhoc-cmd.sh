nproc; lscpu | grep "Model name" || true
cd zzq; bash gen.sh; cargo build -q --release --features loom 2>/dev/null; cp target/release/zzq l; cargo build -q --release --features shuttle 2>/dev/null; cp target/release/zzq s
echo "== loom, the copy with the mistake"; (./l broken 2 2>&1 | grep "^deadlock\|^ok" | head -3) || true
echo "== shuttle, the copy with the mistake"; (./s 20000 broken 2>&1 | grep "^deadlock\|passed" | cut -c1-200 | head -3) || true
( ./l two 3 > two 2>&1; echo "exit $?" >> two ) & ( ./l unpolled 3 > unpolled 2>&1; echo "exit $?" >> unpolled ) & ( ./l three 2 > three 2>&1; echo "exit $?" >> three ) & ( timeout 3000 ./s 1000000 > sh 2>&1; echo "exit $?" >> sh ) & wait
for f in two unpolled three; do echo "== loom $f"; tail -n 40 $f; done; echo "== shuttle"; grep "^shuttle\|^exit\|panicked\|^deadlock\|assertion\|^more\|left\|right" sh | head -20
