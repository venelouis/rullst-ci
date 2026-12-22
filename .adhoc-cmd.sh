set +e; r=0; for p in rullst-auth rullst-security rullst-mail; do cargo test -p $p --all-features --no-fail-fast 2>&1 | grep -vE "^test .* ok$" || r=1; done; exit $r
