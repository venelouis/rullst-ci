python3 - <<"E"
p="cargo-rullst/src/generators/migration_index.rs"; s=open(p).read()
k="(file.rsplit(\x27/\x27).next() == Some(module))"; assert s.count(k)==1
open(p,"w").write(s.replace(k,"(file.is_empty() && module.is_empty())"))
E
cargo test -p cargo-rullst --lib declared_through_a_path > out 2>&1 && echo UNEXPECTED PASS; grep -E "^error|panicked at|^test |test result" out | tail -8
