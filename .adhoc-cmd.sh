set +e; r=0; cargo test -p rullst-orm-macros || r=1; cargo test -p rullst-orm --features drivers-all --no-fail-fast 2>&1 | grep -vE "^test .* ok$" || r=1; exit $r
