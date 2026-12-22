cargo install cargo-mutants --locked --version 27.1.0 >/dev/null 2>&1
git fetch -q --depth 1 origin c224198aee4760cf3a7904b0dc3b2d0471b78e5e
git diff --no-ext-diff --no-renames c224198aee4760cf3a7904b0dc3b2d0471b78e5e HEAD -- '*.rs' > $RUNNER_TEMP/m.diff
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER='prlimit --as=8589934592 --'
cargo mutants --workspace --all-features --in-diff $RUNNER_TEMP/m.diff --exclude 'cargo-rullst/**' --re 'prose.rs:(211|212|266|317|349|353|359|360):' --in-place --timeout 300 --build-timeout 300 -- --lib security > m.txt 2>&1 || r=$?
tail -n 3 m.txt; echo MISSED; cat mutants.out/missed.txt; echo TIMEOUT; cat mutants.out/timeout.txt; exit ${r:-0}
