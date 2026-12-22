b() { CARGO_TARGET_DIR=$PWD/target-$1 cargo test --release -p rullst-orm --features drivers-all --test review_defects --no-run 2>&1 | grep -E '^error' -A6 || true; cp $(ls -t target-$1/release/deps/review_defects-* target-$1/release/build/rullst-orm/*/out/review_defects-* 2>/dev/null | grep -v '\.d$' | head -1) bin-$1; }
b head
git fetch -q --depth=1 origin 0c381212a0b42ef8b2586529a6295811337caabe || true
rm -rf rullst-orm/src rullst-orm-macros/src
git checkout 0c381212a0b42ef8b2586529a6295811337caabe -- rullst-orm/src rullst-orm-macros/src
sed -i '/HEADONLY/d' rullst-orm/tests/review_defects.rs
b base
for i in $(seq 12); do if [ $((i%2)) = 0 ]; then o="base head"; else o="head base"; fi; for v in $o; do echo -n "$v "; REVIEW_BENCH_URL="sqlite://$PWD/b-$v-$i.db?mode=rwc" ./bin-$v --exact bench --nocapture | grep BENCH; done; done
