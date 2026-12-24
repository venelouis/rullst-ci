nproc; lscpu | grep "Model name" || true
R=$PWD
git worktree add -q ../base ac882187a; git worktree add -q ../first 08e4cba87; mkdir -p ../bin
for v in base first; do for c in rullst-ai rullst-security; do mkdir -p ../$v/$c/examples; cp $c/examples/zz_* ../$v/$c/examples/; done; cp rullst-ai/Cargo.toml ../$v/rullst-ai/Cargo.toml; done
build() { d=$R; [ $1 = new ] || d=$R/../$1; (cd $d; CARGO_TARGET_DIR=$R/../t-$1 cargo build --release -q --example zz_rv -p $2; cp $R/../t-$1/release/examples/zz_rv $R/../bin/$2-$1); }
B=$R/../bin
for v in new first; do build $v rullst-ai; done
for r in 1 2 3; do for v in first new; do $B/rullst-ai-$v cancel $v 60000; done; done
cargo build -q --release -p rullst-core --example zz_q; Q=target/release/examples/zz_q
for w in 4 16 64; do for l in 0.5 0.8 0.95; do echo "$w workers"; WORKERS=$w $Q held 4 $l 20; done; done
