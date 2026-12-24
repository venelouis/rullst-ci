set -e
nproc; R=$PWD
git worktree add -q ../base ac882187a
export CARGO_TARGET_DIR=$R/../t
gen() { # tree label
  (cd $1; cargo build -q -p cargo-rullst --bin rullst; cp $CARGO_TARGET_DIR/debug/rullst $R/../cli-$2
   $R/../cli-$2 new $R/../p$2 --default --api --database sqlite --skip-initial-migration > /dev/null
   cd $R/../p$2; $R/../cli-$2 make:chat-session > /dev/null; mkdir -p src/bin; cp $R/rullst-ai/examples/zz_chat.rs.txt src/bin/zz_chat.rs; cp $1/Cargo.lock .)
}
gen $R/../base base; gen $R new; cp -r ../pnew ../pfix
python3 - ../pfix/src/ai/chat_service.rs <<'PY'
import sys
p=sys.argv[1]; s=open(p).read()
old=s[s.index("fn judge(text: &str)"):s.index("impl StatefulChat {")]
new='''async fn judge(text: &str) -> Result<(), AiError> {
    let text = text.to_string();
    let judged = tokio::task::spawn_blocking(move || {
        AiGuardrails::prepare(&AiGuardrails::prepare(&text)?).map(drop)
    });
    judged.await.unwrap_or_else(|_| Err(AiError::Other("the text could not be judged".into())))
}

'''
s=s.replace(old,new).replace("judge(text)?;","judge(text).await?;").replace("judge(&message.content)?;","judge(&message.content).await?;")
open(p,"w").write(s)
PY
diff ../pnew/src/ai/chat_service.rs ../pfix/src/ai/chat_service.rs || true
cat ../pnew/Cargo.toml | grep -n "tokio\|rullst\|profile" 
for v in base new fix; do cd $R/../p$v; n=$(grep -m1 '^name' Cargo.toml | cut -d'"' -f2); cargo run -q --bin $n -- db:migrate | tail -2; [ $v = fix ] && cargo clippy -q --bin $n -- -D warnings && echo "clippy of the variant is clean"; cargo build -q --release --bin zz_chat; cp $CARGO_TARGET_DIR/release/zz_chat $R/../zz-$v; done
for r in 1 2; do for v in base new fix; do cd $R/../p$v; $R/../zz-$v $v; done; done
