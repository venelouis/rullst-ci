nproc; lscpu | grep "Model name" || true
R=$PWD; B=$R/../bin; mkdir -p $B ../ex; cp zz_rv.rs.txt ../ex/zz_rv.rs
git worktree add -q ../base ac882187a; git worktree add -q ../head 08e4cba87
for v in base head; do mkdir -p ../$v/rullst-ai/examples; cp ../ex/zz_rv.rs ../$v/rullst-ai/examples/; (cd ../$v; CARGO_TARGET_DIR=$R/../t-$v cargo build --release -q --example zz_rv -p rullst-ai; cp ../t-$v/release/examples/zz_rv $B/$v); done
mkdir -p rullst-ai/examples; cp ../ex/zz_rv.rs rullst-ai/examples/
F=rullst-core/src/work_queue.rs
for n in 1 2 4 8 max; do x=$n; [ $n != max ] || x=u64::MAX; sed -i "s/^const OLDEST_EVERY: u64 = .*;/const OLDEST_EVERY: u64 = $x;/" $F; cargo build --release -q --example zz_rv -p rullst-ai; cp target/release/examples/zz_rv $B/q$n; done
V="base head q1 q2 q4 q8 qmax"
echo "== open"
for r in 1 2; do for k in "8 1 0" "8 1 16" "32 1 16"; do for v in $V; do timeout 120 $B/$v open $v $k || echo "$v $k: timeout"; done; done; done
echo "== slow chats with much history"
for v in base head q1 q4; do timeout 300 $B/$v open $v 8 16 0 || true; done
echo "== programs"
for a in "32 60 5" "100 60 20"; do for v in base head q4; do timeout 60 $B/$v import $v $a || true; done; done
for v in base q4; do timeout 120 $B/$v unpolled $v 1 || true; done
for n in 1 2 3 4 5 6 7; do timeout 60 $B/q4 deadlock q4 $n || true; done
for v in base head q4; do $B/$v cancel $v; $B/$v deadline $v; done
for v in base head q4 base head q4; do $B/$v steady $v; $B/$v lat $v; done
for v in base head q4; do timeout 200 $B/$v mem $v 100 || true; timeout 200 $B/$v mem $v 400 || true; done
$B/q4 nothread q4
$B/base diff x 30000 > ../d-base; $B/q4 diff x 30000 > ../d-new; cmp ../d-base ../d-new && echo "verdicts identical: $(wc -l < ../d-new) rows"
echo "== one CPU"
for v in base q4; do WORKERS=1 timeout 60 taskset -c 0 $B/$v import $v 32 60 20 || true; done
echo "== passwords"
cp zz_unpolled.rs.txt rullst-auth/tests/zz_unpolled.rs; cargo test -q --release -p rullst-auth --test zz_unpolled -- --nocapture 2>&1 | grep RESULT
