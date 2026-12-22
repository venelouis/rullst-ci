cargo install cargo-mutants --locked --version 27.1.0 >/dev/null 2>&1
git fetch -q --depth 1 origin c224198aee4760cf3a7904b0dc3b2d0471b78e5e
git diff --no-ext-diff --no-renames c224198aee4760cf3a7904b0dc3b2d0471b78e5e HEAD -- '*.rs' > $RUNNER_TEMP/m.diff
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER='prlimit --as=8589934592 --'
cargo mutants --workspace --all-features --in-diff $RUNNER_TEMP/m.diff --exclude 'cargo-rullst/**' -f '**/waf/additions.rs' -f '**/waf/calls.rs' -f '**/waf/clause.rs' -f '**/waf/detect.rs' -f '**/waf/entities.rs' -f '**/waf/pairs.rs' -f '**/waf/separators.rs' --in-place --shard 12/14 --timeout 300 --build-timeout 300 -- --lib security > m.txt 2>&1 || r=$?
tail -n 3 m.txt; echo MISSED; cat mutants.out/missed.txt; echo TIMEOUT; cat mutants.out/timeout.txt; exit ${r:-0}
