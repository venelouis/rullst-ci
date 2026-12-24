python3 - <<"E"
p="cargo-rullst/src/generators/migration_index.rs"; s=open(p).read()
k="(file.rsplit(\x27/\x27).next() == Some(module))"; assert s.count(k)==1
open(p,"w").write(s.replace(k,"(file.is_empty() && module.is_empty())"))
E
if cargo test -p cargo-rullst --bins --lib declared_through_a_path > out 2>&1; then echo UNEXPECTED PASS; tail -5 out; exit 1; fi; grep -E "panicked|test result|error" out | head; echo FAILS WITHOUT THE FIX
