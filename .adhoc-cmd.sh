nproc; R=$PWD; git worktree add -q ../base ac882187a; mkdir -p ../base/rullst-security/examples; cp rullst-security/examples/zz_reach.rs ../base/rullst-security/examples/; cp rullst-security/Cargo.toml ../base/rullst-security/
cargo build -q --release -p rullst-security --example zz_reach; (cd ../base; CARGO_TARGET_DIR=$R/../t-base cargo build -q --release -p rullst-security --example zz_reach)
for g in waf rasp; do for w in tower-timeout race-of-two batch-4 batch-8 batch-12 batch-16; do timeout 90 target/release/examples/zz_reach $g $w || echo "exit $?"; done; done
echo "== rc.2 (ac882187)"; for g in waf rasp; do for w in batch-16 test-client; do timeout 90 ../t-base/release/examples/zz_reach $g $w || echo "exit $?"; done; done
