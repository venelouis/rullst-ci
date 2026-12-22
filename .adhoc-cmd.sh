cargo install cargo-mutants --locked --version 27.1.0 >/dev/null 2>&1
git fetch -q --depth 1 origin acad7dfecbd11d76431f092954d84193dfa770a8
git diff --no-ext-diff --no-renames acad7dfecbd11d76431f092954d84193dfa770a8 HEAD -- '*.rs' > $RUNNER_TEMP/m.diff
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_RUNNER='prlimit --as=8589934592 --'
cargo mutants --workspace --all-features --in-diff $RUNNER_TEMP/m.diff --exclude 'cargo-rullst/**' --re 'in (first_word|find|chain|group_start|continues_a_condition|Gap::at)$' --in-place --timeout 300 --build-timeout 300 -- --lib security > m.txt 2>&1 || r=$?
tail -n 3 m.txt; echo MISSED; cat mutants.out/missed.txt; echo TIMEOUT; cat mutants.out/timeout.txt; exit ${r:-0}
