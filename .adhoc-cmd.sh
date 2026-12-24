set -e
nproc; lscpu | grep "Model name" || true
R=$PWD
git worktree add -q ../base ac882187a
git worktree add -q ../pool 08e4cba87
for v in base pool; do cp -r rullst-ai/examples ../$v/rullst-ai/; cp -r rullst-security/examples ../$v/rullst-security/; done
python3 - ../pool/rullst-ai/src/ai/guardrails/off_worker.rs <<'PY'
import sys,re
p=sys.argv[1]; s=open(p).read()
a=s.index("    let started = std::thread::Builder::new()"); b=s.index("/// The error for a text whose reading did not finish")
s=s[:a]+"""    tokio::task::spawn_blocking(move || {
        let _permit = permit;
        let result = read(&Caller(&|| !reply.is_closed()));
        let _ = reply.send(result);
    });
    verdict.await.map_err(|_| unread())
}

"""+s[b:]
open(p,"w").write(s)
PY
mkdir -p ../bin
build() { # variant crate
  d=$R; [ $1 = new ] || d=$R/../$1
  (cd $d; CARGO_TARGET_DIR=$R/../t-$1 cargo build --release -q --example zz_rv -p $2; cp $R/../t-$1/release/examples/zz_rv $R/../bin/$2-$1)
}
B=$R/../bin
git worktree add -q ../late 08e4cba87; cp -r rullst-ai/examples ../late/rullst-ai/; python3 - ../late/rullst-ai/src/ai/guardrails/off_worker.rs <<'PY'
import sys
p=sys.argv[1]; s=open(p).read()
s=s.replace('''    let text = text.to_string();
    on_own_thread(&READINGS, move |_| AiGuardrails::prepare(&text)).await?''','''    let permit = permit(&READINGS).await?;
    let text = text.to_string();
    on_own_thread(permit, move |_| AiGuardrails::prepare(&text)).await?''')
s=s.replace('''        let messages = messages.to_vec();
        on_own_thread(&READINGS, move |caller| {''','''        let permit = permit(&READINGS).await?;
        let messages = messages.to_vec();
        on_own_thread(permit, move |caller| {''')
s=s.replace('''    on_own_thread(&READINGS, move |_| read()).await''','''    on_own_thread(permit(&READINGS).await?, move |_| read()).await''')
s=s.replace('''    permits: &Arc<Semaphore>,
    read: impl''','''    permit: tokio::sync::OwnedSemaphorePermit,
    read: impl''')
s=s.replace('''    let permit = Arc::clone(permits)
        .acquire_owned()
        .await
        .map_err(|_| unread())?;
    let read = Arc::new(read);''','''    let read = Arc::new(read);''')
s=s.replace('''/// Runs `read` on a thread of its own once''','''async fn permit(permits: &Arc<Semaphore>) -> Result<tokio::sync::OwnedSemaphorePermit, AiError> {
    Arc::clone(permits).acquire_owned().await.map_err(|_| unread())
}

/// Runs `read` on a thread of its own once''')
open(p,"w").write(s)
PY
git -C ../late diff --stat
for v in base new late; do build $v rullst-ai; done
for r in 1 2; do for v in base new late; do for n in 100 400; do $B/rullst-ai-$v mem $v $n; done; done; done
$B/rullst-ai-new shapes
for r in 1 2 3; do for v in base new late; do $B/rullst-ai-$v fair $v 8 1; done; done
$B/rullst-ai-late deadlock late
