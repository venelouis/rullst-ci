nproc; lscpu | grep "Model name" || true
R=$PWD
git worktree add -q ../base ac882187a; git worktree add -q ../first 08e4cba87; mkdir -p ../bin
for v in base first; do for c in rullst-ai rullst-security; do mkdir -p ../$v/$c/examples; cp $c/examples/zz_* ../$v/$c/examples/; done; cp rullst-ai/Cargo.toml ../$v/rullst-ai/Cargo.toml; done
build() { d=$R; [ $1 = new ] || d=$R/../$1; (cd $d; CARGO_TARGET_DIR=$R/../t-$1 cargo build --release -q --example zz_rv -p $2; cp $R/../t-$1/release/examples/zz_rv $R/../bin/$2-$1); }
B=$R/../bin
for v in base new first; do build $v rullst-ai; done; build base rullst-security; build new rullst-security
( $B/rullst-ai-base diff x 30000 > ../d-base; $B/rullst-ai-new diff x 30000 > ../d-new ) 2>&1; cmp ../d-base ../d-new && echo "AI verdicts identical: $(wc -l < ../d-new) rows"
$B/rullst-security-base diff x 6000 > ../s-base; $B/rullst-security-new diff x 6000 > ../s-new; cmp ../s-base ../s-new && echo "prompt filter answers identical: $(wc -l < ../s-new) rows"
for r in 1 2 3 4; do timeout 120 $B/rullst-ai-new unpolled new 1; done; timeout 120 $B/rullst-ai-first unpolled first 1 || true; for n in 0 2; do timeout 120 $B/rullst-ai-new unpolled new $n; done
echo "-- one CPU"; for n in 0 1; do for r in 1 2; do WORKERS=1 timeout 120 taskset -c 0 $B/rullst-ai-new unpolled new $n || true; done; done
for n in 1 2 3 4 5 6 7; do for r in 1 2 3; do timeout 60 $B/rullst-ai-new deadlock new $n || true; done; done
for r in 1 2 3; do for a in "8 30 20" "16 30 20" "32 60 20" "32 60 5" "100 60 20" "16 3 2"; do timeout 60 $B/rullst-ai-new import new $a || true; done; done; timeout 60 $B/rullst-ai-first import first 32 60 5 || true
echo "-- one CPU"; for r in 1 2; do for a in "8 30 20" "16 30 20" "32 60 20" "4 60 5" "16 3 2"; do WORKERS=1 timeout 60 taskset -c 0 $B/rullst-ai-new import new $a || true; done; done
echo "-- two CPUs"; for r in 1 2; do for a in "8 30 20" "16 30 20" "32 60 20"; do WORKERS=2 timeout 60 taskset -c 0,1 $B/rullst-ai-new import new $a || true; done; done
for v in base new; do $B/rullst-ai-$v paused $v; done
for v in base new first; do for i in 1 2; do $B/rullst-ai-$v cancel $v; done; $B/rullst-ai-$v deadline $v; done
for v in base new; do $B/rullst-ai-$v nothread $v; done; $B/rullst-ai-new stack; RUST_MIN_STACK=400000 $B/rullst-ai-new stack
