cargo fmt --all --check
cargo clippy -p rullst-core --all-features --all-targets -- -D warnings 2>&1 | tail -3
curl -sSfL https://github.com/cargo-bins/cargo-binstall/releases/latest/download/cargo-binstall-x86_64-unknown-linux-musl.tgz | tar xz -C ~/.cargo/bin
cargo binstall -y cargo-mutants@27.1.0 2>&1 | tail -1
set +e
cargo mutants -p rullst-core --all-features --in-place --timeout 300 --build-timeout 300 \
 --file "rullst-core/src/security/waf/{collapse,pairs,prose}.rs" \
 --re "collapse.rs:125:5: replace contains -> bool with true" \
 --re "pairs.rs:31[4-9]:9: delete match arm" \
 --re "pairs.rs:339:71: " \
 --re "prose.rs:187:32: " \
 --re "prose.rs:282:23: " -- --lib security::waf
s=$?; echo caught; cat mutants.out/caught.txt; echo missed; cat mutants.out/missed.txt; exit $s
