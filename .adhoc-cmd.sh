cargo test -q -p rullst-core --all-features --lib work_queue
cargo test -q -p rullst-auth --all-features --lib password
cargo test -q -p rullst-mail --all-features --lib inspection
cargo test -q -p rullst-ai --all-features --lib -- off_worker messages streaming evaluation rag
cargo test -q -p rullst-ai --test guardrail_off_worker
cargo test -q -p cargo-rullst --bin rullst chat || cargo test -q -p cargo-rullst chat
# The new tests against the code before this round.
OLD=08e4cba87
cp rullst-auth/src/auth/password_tests.rs /tmp/a; cp rullst-mail/src/inspection/blocking.rs /tmp/m
R=$PWD; git worktree add -q ../old $OLD; cd ../old; export CARGO_TARGET_DIR=$R/target
cp $R/rullst-ai/tests/guardrail_off_worker.rs rullst-ai/tests/
python3 - /tmp/a rullst-auth/src/auth/password_tests.rs /tmp/m rullst-mail/src/inspection/blocking.rs <<'PY'
import sys
new=open(sys.argv[1]).read(); a=new.index("/// An import that verifies each hash"); b=new.index("#[tokio::test]\nasync fn work_that_panics")
open(sys.argv[2],"a").write("\n"+new[a:b])
new=open(sys.argv[3]).read(); a=new.index("    /// A program that holds scans"); b=new.index("    #[test]\n    fn without_a_runtime")
p=sys.argv[4]; s=open(p).read(); at=s.index("    #[test]\n    fn without_a_runtime"); open(p,"w").write(s[:at]+new[a:b]+s[at:])
PY
touch rullst-*/src/lib.rs
echo "== before: AI"; cargo test -q -p rullst-ai --test guardrail_off_worker 2>&1 | grep -E "^test |FAILED|panicked|left|right|result" || true
echo "== before: password"; cargo test -q -p rullst-auth --lib not_polled 2>&1 | grep -E "FAILED|panicked|left|right|result|error" || true
echo "== before: mail"; cargo test -q -p rullst-mail --lib not_polled 2>&1 | grep -E "FAILED|panicked|left|right|result|error" || true
cd $R; touch rullst-*/src/lib.rs
echo "== new code without the stream fix"
sed -i 's/unless_cancelled(cancellation, prepare_messages(messages)).await?/prepare_messages(messages).await?/; /^use .*unless_cancelled;/d' rullst-ai/src/ai/providers/{anthropic_stream,gemini_stream,openai_compatible/stream}.rs
cargo test -q -p rullst-ai --lib cancelling_a_stream 2>&1 | grep -E "FAILED|panicked|result|^error" || true
cd $R; git checkout -q rullst-ai/src/ai/providers
cargo clippy -q -p rullst-core -p rullst-ai -p rullst-security -p rullst-auth -p rullst-mail -p cargo-rullst --all-features --all-targets --keep-going -- -D warnings
