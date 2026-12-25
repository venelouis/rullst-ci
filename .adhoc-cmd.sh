nproc; lscpu | grep "Model name" || true
R=$PWD; git worktree add -q ../base ac882187a; mkdir -p ../bin ../base/rullst-auth/examples
cp rullst-auth/examples/zz_pw.rs ../base/rullst-auth/examples/; cp rullst-auth/Cargo.toml ../base/rullst-auth/Cargo.toml
for v in base new; do d=$R; [ $v = new ] || d=$R/../$v; (cd $d; CARGO_TARGET_DIR=$R/../t-$v cargo build --release -q -p rullst-auth --example zz_pw); cp $R/../t-$v/release/examples/zz_pw $R/../bin/pw-$v; done
B=$R/../bin; p() { timeout 150 $B/pw-$v $1 $v $2 || echo "$v $1 $2: exit $?"; }
for v in base new; do bad=0; s=$(date +%s%N); for i in $(seq 300); do timeout 20 $B/pw-$v exit $v $((i % 40)) > /dev/null 2>&1 || bad=$((bad+1)); done; echo "exit $v: 300 processes that end while 16 hashes run or wait: $bad ended badly, $(( ($(date +%s%N) - s) / 300000000 )) ms each"; done
