nproc; lscpu | grep "Model name" || true
R=$PWD
git worktree add -q ../base ac882187a; git worktree add -q ../first 08e4cba87; mkdir -p ../bin
for v in base first; do for c in rullst-ai rullst-security; do mkdir -p ../$v/$c/examples; cp $c/examples/zz_* ../$v/$c/examples/; done; cp rullst-ai/Cargo.toml ../$v/rullst-ai/Cargo.toml; done
build() { d=$R; [ $1 = new ] || d=$R/../$1; (cd $d; CARGO_TARGET_DIR=$R/../t-$1 cargo build --release -q --example zz_rv -p $2; cp $R/../t-$1/release/examples/zz_rv $R/../bin/$2-$1); }
B=$R/../bin
for v in base new first; do build $v rullst-ai; done
for r in 1 2; do for k in "0 1" "4 1" "8 1" "32 1" "8 16"; do for v in base first new; do timeout 300 $B/rullst-ai-$v open $v $k || true; done; done; done
for r in 1 2; do for v in base first new; do $B/rullst-ai-$v steady $v 2100; done; done
for v in base first new; do for n in 100 400; do $B/rullst-ai-$v mem $v $n; done; done
