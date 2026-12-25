nproc; lscpu | grep "Model name" || true
R=$PWD; git worktree add -q ../base ac882187a; mkdir -p ../bin ../base/rullst-auth/examples
cp rullst-auth/examples/zz_pw.rs ../base/rullst-auth/examples/; cp rullst-auth/Cargo.toml ../base/rullst-auth/Cargo.toml
for v in base new; do d=$R; [ $v = new ] || d=$R/../$v; (cd $d; CARGO_TARGET_DIR=$R/../t-$v cargo build --release -q -p rullst-auth --example zz_pw); cp $R/../t-$v/release/examples/zz_pw $R/../bin/pw-$v; done
B=$R/../bin; p() { timeout 150 $B/pw-$v $1 $v $2 || echo "$v $1 $2: exit $?"; }
for v in base new; do p paused; p order; p left; done
for r in 1 2 3; do for v in base new; do p one; done; done
for r in 1 2; do for n in 16 200 1000; do for v in base new; do p burst $n; done; done; done
for v in base new; do p leave; done
