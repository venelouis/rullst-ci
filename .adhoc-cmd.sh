set +e
cargo test -p rullst --all-features --doc -- crate_security framework_spec; echo "RC doc $?"
