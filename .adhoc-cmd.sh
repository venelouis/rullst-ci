set +e
cargo test -p rullst-security --lib form_guard 2>&1 | grep -E "^test |result"
sed -i "s/c == '-' ||/c != '-' ||/" rullst-security/src/form_guard.rs; git diff --stat; grep -n "!= .-." rullst-security/src/form_guard.rs
cargo test -p rullst-security --lib form_guard::tests::long 2>&1 | grep -E "^test |result|panicked|^[a@.]"
