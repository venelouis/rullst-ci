nproc; lscpu | grep "Model name" || true
R=$PWD; B=$R/../bin; mkdir -p $B ../ex; cp zz_rv.rs.txt ../ex/zz_rv.rs
git worktree add -q ../base ac882187a; git worktree add -q ../head 08e4cba87
for v in base head; do mkdir -p ../$v/rullst-ai/examples; cp ../ex/zz_rv.rs ../$v/rullst-ai/examples/; (cd ../$v; CARGO_TARGET_DIR=$R/../t-$v cargo build --release -q --example zz_rv -p rullst-ai; cp ../t-$v/release/examples/zz_rv $B/$v); done
mkdir -p rullst-ai/examples; cp ../ex/zz_rv.rs rullst-ai/examples/; cargo build --release -q --example zz_rv -p rullst-ai; cp target/release/examples/zz_rv $B/new
V="base head new"
for r in 1 2; do for k in "8 1 0" "32 1 0" "8 1 16" "32 1 16" "8 16 0"; do for v in $V; do timeout 200 $B/$v open $v $k || echo "$v $k: timeout"; done; done; done
for a in "32 60 5" "100 60 20"; do timeout 60 $B/new import new $a || true; done
timeout 120 $B/new unpolled new 1 || true
for n in 1 2 3 4 5 6 7; do timeout 60 $B/new deadlock new $n || true; done
for v in $V; do timeout 100 $B/$v deadline $v; done
for v in $V; do $B/$v steady $v; done
for v in $V; do timeout 100 $B/$v nothread $v; done
$B/base diff x 30000 > ../d-base; $B/new diff x 30000 > ../d-new; cmp ../d-base ../d-new && echo "verdicts identical: $(wc -l < ../d-new) rows"
cp zz_unpolled.rs.txt rullst-auth/tests/zz_unpolled.rs; cargo test -q --release -p rullst-auth --test zz_unpolled -- --nocapture 2>&1 | grep RESULT
