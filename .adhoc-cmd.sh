nproc; lscpu | grep "Model name" || true
R=$PWD; git worktree add -q ../base ac882187a; mkdir -p ../bin ../base/rullst-auth/examples
cp rullst-auth/examples/zz_pw.rs ../base/rullst-auth/examples/; cp rullst-auth/Cargo.toml ../base/rullst-auth/Cargo.toml
for v in base new; do d=$R; [ $v = new ] || d=$R/../$v; (cd $d; CARGO_TARGET_DIR=$R/../t-$v cargo build --release -q -p rullst-auth --example zz_pw); cp $R/../t-$v/release/examples/zz_pw $R/../bin/pw-$v; done
B=$R/../bin; p() { timeout 150 $B/pw-$v $1 $v $2 || echo "$v $1 $2: exit $?"; }
for r in 1 2; do for x in 0.5 0.9; do for v in base new; do p open $x; done; done; done
for r in 1 2; do for x in 0 16; do for v in base new; do p known $x; done; done; done
