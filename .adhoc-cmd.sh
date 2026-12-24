set -e
nproc; R=$PWD
git worktree add -q ../base ac882187a
export CARGO_TARGET_DIR=$R/../t
gen() { # tree label
  (cd $1; cargo build -q -p cargo-rullst --bin rullst; cp $CARGO_TARGET_DIR/debug/rullst $R/../cli-$2
   $R/../cli-$2 new $R/../p$2 --default --api --database sqlite --skip-initial-migration > /dev/null
   cd $R/../p$2; $R/../cli-$2 make:chat-session > /dev/null; mkdir -p src/bin; cp $R/rullst-ai/examples/zz_chat.rs.txt src/bin/zz_chat.rs; cp $R/rullst-ai/examples/zz_judge.rs.txt src/bin/zz_judge.rs; cp $1/Cargo.lock .)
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
sed -i 's/^name = .*/name = "pfix"/; ' ../pfix/Cargo.toml; grep -n '^name' ../pfix/Cargo.toml
for v in base new fix; do cd $R/../p$v; export CARGO_TARGET_DIR=$R/../t; n=$(grep -m1 '^name' Cargo.toml | cut -d'"' -f2); (cd ../pnew; :); cargo run -q --bin $n -- db:migrate | tail -1; export CARGO_TARGET_DIR=$R/../t-$v; cargo build -q --release --bin zz_chat --bin zz_judge; cp $CARGO_TARGET_DIR/release/zz_chat $R/../zz-$v; cp $CARGO_TARGET_DIR/release/zz_judge $R/../zj-$v; done
cd $R/..
cmp zz-new zz-fix || true
for r in 1 2 3 4; do for v in base new fix; do ./zj-$v $v; done; done
for r in 1 2; do for v in base new fix; do cd $R/../p$v; $R/../zz-$v $v; done; done
