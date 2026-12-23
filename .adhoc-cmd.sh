set +e
export ZZ_FILES="$(git ls-files | grep -E "\.(js|css|svg|html|template)$|/src/.*\.rs$" | grep -vE "^docs/|/tests?/|_tests?\.rs|^\.github|^images")"
cargo test -p rullst-core --test zz_probe -- --nocapture 2>&1 | grep -vE "Compiling|Download"
