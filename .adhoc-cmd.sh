R=$PWD
git worktree add -q ../base ac882187a; cp -r rullst-ai/examples ../base/rullst-ai/; mkdir ../bin
for v in base new; do d=$R; [ $v = base ] && d=$R/../base; cd $d; CARGO_TARGET_DIR=$R/../t-$v cargo build --release -q --example zz_load -p rullst-ai; cp $R/../t-$v/release/examples/zz_load $R/../bin/$v; cd $R; done
for r in 1 2; do for v in base new; do ../bin/$v $v; done; done
