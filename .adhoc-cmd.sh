set +e
G=rullst-studio/src/nl_sql/guard.rs; H=rullst-studio/src/nl_sql/handlers.rs
t() { timeout 300 cargo test -p rullst-studio --all-features --lib -- nl_sql 2>&1 | grep -E "^test .*FAILED|^error|-->|test result" | sort -u | head -12; }
echo "== base"; t
m() { echo "== MUTANT $3"; cp $1 /tmp/keep; python3 - "$1" "$2" "$3" <<'P'
import sys
p,a,b=sys.argv[1:];s=open(p).read();assert s.count(a)==1,(s.count(a),a);open(p,'w').write(s.replace(a,b))
P
  t; cp /tmp/keep $1; touch $1; }
m $G "bytes.get(i + 1) == Some(&quote)" "bytes.get(i - 1) == Some(&quote)"
m $G "b'-' if bytes.get(i + 1)" "b'-' if bytes.get(i - 1)"
m $G "b'/' if bytes.get(i + 1)" "b'/' if bytes.get(i - 1)"
m $G "b'*' if bytes.get(i + 1)" "b'*' if bytes.get(i - 1)"
m $G "!bytes.get(i + 1).is_some_and" "!bytes.get(i - 1).is_some_and"
m $H "16 * 1024" "16 + 1024"
cargo clippy -p rullst-studio --all-features --all-targets -- -D warnings 2>&1 | grep -E "^error|-->|Finished"
