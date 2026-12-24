nproc; lscpu | grep "Model name" || true
R=$PWD
git worktree add -q ../base ac882187a; git worktree add -q ../first 08e4cba87; mkdir -p ../bin
for v in base first; do for c in rullst-ai rullst-security; do mkdir -p ../$v/$c/examples; cp $c/examples/zz_* ../$v/$c/examples/; done; cp rullst-ai/Cargo.toml ../$v/rullst-ai/Cargo.toml; done
build() { d=$R; [ $1 = new ] || d=$R/../$1; (cd $d; CARGO_TARGET_DIR=$R/../t-$1 cargo build --release -q --example zz_rv -p $2; cp $R/../t-$1/release/examples/zz_rv $R/../bin/$2-$1); }
B=$R/../bin
for v in base new first; do build $v rullst-ai; done
for l in 50 90 110 150; do for v in base first new; do timeout 400 $B/rullst-ai-$v flood $v 2100 $l 30 || true; done; done
for v in base first new; do timeout 400 $B/rullst-ai-$v pile $v 1000 || true; done
for k in 8 64 600 1500; do timeout 600 $B/rullst-ai-new pool new $k || true; done
