set +e
export CARGO_PROFILE_DEV_DEBUG=0
f() { grep -E "^test .*FAILED|^error|-->|test result" | sort -u | head -${1:-12}; }
H=rullst-core/src/testing/html_check.rs; N=rullst-core/src/server/limits/connections.rs; S=rullst-core/src/storage/stream/mod.rs; D=rullst-orm/src/privacy/settings/dotenv_cache.rs
core() { cargo test -p rullst-core --all-features --lib -- html_check connections:: storage::stream pii_scan storage::cloud::stream 2>&1 | f; }
orm() { cargo test -p rullst-orm --all-features --lib -- dotenv_cache 2>&1 | f; }
echo "== base"; core; orm
m() { # suite file old new
  echo "== MUTANT $2: $4"; cp $2 /tmp/keep; python3 - "$2" "$3" "$4" <<'P'
import sys
p,a,b=sys.argv[1:];s=open(p).read();assert s.count(a)==1,(s.count(a),a);open(p,'w').write(s.replace(a,b))
P
  $1; cp /tmp/keep $2; touch $2; }
L="start + opener + offset + close.len()"
m core $H "$L" "start + opener + offset - close.len()"
m core $H "$L" "start + opener + offset * close.len()"
m core $H "$L" "start + opener * offset + close.len()"
m core $H "$L" "start * opener + offset + close.len()"
m core $N "        self.stream.is_write_vectored()" "        true"
m core $N "        Pin::new(&mut self.stream).poll_flush(cx)" "        { let _ = cx; let _ = &mut self; Poll::from(Ok(())) }"
m core $N "        Pin::new(&mut self.stream).poll_shutdown(cx)" "        { let _ = cx; let _ = &mut self; Poll::from(Ok(())) }"
m core $S "usize = 64 * 1024" "usize = 64 + 1024"
m core $S "usize = 64 * 1024" "usize = 64 / 1024"
m core $S "u64 = 5 * 1024 * 1024 * 1024" "u64 = 5 + 1024 * 1024 * 1024"
m orm $D "std::env::var(name).ok().as_deref() == recorded" "std::env::var(name).ok().as_deref() != recorded"
cargo clippy -p rullst-core -p rullst-orm --all-features --all-targets -- -D warnings 2>&1 | grep -E "^error|-->|Finished"
