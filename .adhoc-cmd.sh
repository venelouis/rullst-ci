nproc; lscpu | grep "Model name"
R=$PWD
git worktree add -q ../base ac882187a
for v in half pool; do cp -r $R ../$v; done
cp -r rullst-ai/examples ../base/rullst-ai/; cp -r rullst-security/examples ../base/rullst-security/
sed -i 's/map_or(1, std::num::NonZero::get)/map_or(1, |n| (n.get()\/2).max(1))/' ../half/rullst-ai/src/ai/guardrails/off_worker.rs
sed -i 's/cpus.clamp(2, 1024)/(cpus \/ 2).max(1)/' ../half/rullst-security/src/inspection.rs
git -C ../half diff --stat HEAD | tail -1; grep -n "get()/2" ../half/rullst-ai/src/ai/guardrails/off_worker.rs
mkdir ../bin
for v in base new half; do d=../$v; [ $v = new ] && d=$R; (cd $d; CARGO_TARGET_DIR=$R/../t-$v cargo build --release -q --example zz_load -p rullst-ai; cp $R/../t-$v/release/examples/zz_load $R/../bin/ai-$v; CARGO_TARGET_DIR=$R/../t-$v cargo build --release -q --example zz_load -p rullst-security; cp $R/../t-$v/release/examples/zz_load $R/../bin/sec-$v); done
for r in 1 2 3; do for v in base new half; do ../bin/ai-$v $v; done; done
for r in 1 2 3; do for v in base new half; do ../bin/sec-$v $v; done; done
