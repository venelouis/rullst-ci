nproc; lscpu | grep "Model name" || true; R=$PWD
git worktree add -q ../base ac882187a
set -x; export CARGO_TARGET_DIR=$R/../t
gen() { # tree label
  (cd $1; export CARGO_TARGET_DIR=$R/../tc-$2; cargo build -q -p cargo-rullst --bin rullst; cp $CARGO_TARGET_DIR/debug/rullst $R/../cli-$2
   $R/../cli-$2 new $R/../p$2 --default --api --database sqlite --skip-initial-migration 2>&1 | tail -n 8
   cd $R/../p$2; $R/../cli-$2 make:chat-session 2>&1 | tail -n 5; ls src src/ai; mkdir -p src/bin; cp $R/rullst-ai/examples/zz_chat.rs.txt src/bin/zz_chat.rs; cp $1/Cargo.lock .)
}
gen $R/../base base; gen $R new
grep -n "path = " ../pbase/Cargo.toml ../pnew/Cargo.toml; grep -n "async fn judge" -A 12 ../pnew/src/ai/chat_service.rs; grep -n "judge(" ../pnew/src/ai/chat_service.rs
for v in base new; do cd $R/../p$v; export CARGO_TARGET_DIR=$R/../t-$v; n=$(grep -m1 '^name' Cargo.toml | cut -d'"' -f2); echo "$n"; cargo run -q --bin $n -- db:migrate | tail -n 1; cargo clippy -q --bin $n -- -D warnings && echo "clippy $v clean"; cargo build -q --release --bin zz_chat; cp $CARGO_TARGET_DIR/release/zz_chat $R/../zz-$v; done
cd $R/..; cmp zz-base zz-new || true
for r in 1 2; do for v in base new; do cd $R/../p$v; $R/../zz-$v $v; done; done
