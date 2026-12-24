python3 .github/check-unsafe-allowlist.py; python3 .github/test-check-unsafe-allowlist.py 2>&1 | tail -n 3
for f in queue-sqlite strict-sqlite "strict-postgres" "" ; do echo "== clippy [$f]"; cargo clippy -p rullst-core --no-default-features --features "$f" --all-targets -- -D warnings 2>&1 | grep -vE "Compiling|Checking|Download" | tail -n 30; done
echo "== clippy all"; cargo clippy -p rullst-core -p rullst-orm -p rullst-capital --all-features --all-targets -- -D warnings 2>&1 | grep -vE "Compiling|Checking|Download" | tail -n 40
echo "== api"; for c in rullst-core rullst-orm rullst-capital; do python3 .github/public-api.py --check $c 2>&1 | tail -n 5; done
echo "== before"
B=rullst-core/src/db/backup
git show HEAD~1:$B/previous.rs > $B/previous.rs
git show HEAD~1:$B/restore.rs > $B/restore.rs
python3 - <<'P'
import re
p='rullst-core/src/db/backup/preserved_files_tests.rs'
s=open(p).read()
i=s.index("#[tokio::test]\nasync fn the_space_for"); j=s.index("/// The `-wal` is a file with a hole")
open(p,'w').write(s[:i]+s[j:])
p='rullst-core/src/db/backup/install.rs'
s=open(p).read()
a="set_leftovers_aside(fs, target, id)?"
assert a in s
open(p,'w').write(s.replace(a,'set_aside(fs, target, id).map_err(|f| f.put_back(fs, "x"))?'))
P
cargo test -p rullst-core --features drivers-all --lib -- db::backup > /tmp/o 2>&1; grep -E "^error|^test .*FAILED|test result|panicked" -A2 /tmp/o | cut -c1-250 | head -n 90
