set +e
F=0; t(){ echo "== $*"; "$@" 2>&1 | grep -vE "^test .* ok$|Compiling|Downloaded|Running|^running|^$" | tail -40; [ ${PIPESTATUS[0]} = 0 ] || { F=1; echo FAILED; }; }
t cargo fmt --all --check
t cargo test -p rullst-iot --all-features
t cargo test -p rullst-labs --all-features
t cargo test -p rullst-media --all-features
t cargo test -p rullst --features iot-ingest --lib iot_ingest
t cargo clippy -p rullst-iot -p rullst-labs -p rullst-media -p rullst --all-features --all-targets -- -D warnings
exit $F
