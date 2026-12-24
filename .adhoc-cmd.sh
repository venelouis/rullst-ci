cargo test --release -p rullst-auth --test zz_unpolled -- --nocapture > out 2>&1 || true; echo WITH QUEUE; grep -E "RESULT|^error|test result|panicked" out
python3 - <<"E"
p="rullst-auth/src/auth/password.rs"; s=open(p).read()
k="Arc::clone(permits).acquire_owned().await.ok()"; assert s.count(k)==1
open(p,"w").write(s.replace(k,"Arc::clone(permits).try_acquire_owned().ok()"))
E
cargo test --release -p rullst-auth --test zz_unpolled -- --nocapture > out 2>&1 || true; echo AS IN RC.1; grep -E "RESULT|^error|test result|panicked" out
