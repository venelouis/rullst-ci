set +e
mkdir -p /tmp/k; printf '#!/bin/sh\necho x >> /tmp/k/started\nexec sleep 98765\n' > /tmp/k/rustfmt; chmod 755 /tmp/k/rustfmt
cat > /tmp/k/kill.py <<'PY'
import subprocess,random,signal,time,os,sys
def loop(label,exe,test):
    for sig in (signal.SIGINT,signal.SIGTERM,signal.SIGQUIT,signal.SIGKILL):
        open('/tmp/k/started','w').close(); survived=0
        for _ in range(400):
            p=subprocess.Popen([exe,test,'--exact'],env={**os.environ,'RULLST_TEST_HUNG_RUSTFMT':'/tmp/k/rustfmt'},start_new_session=True,stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL)
            time.sleep(random.random()*0.03); p.send_signal(sig)
            try: p.wait(3)
            except subprocess.TimeoutExpired: survived+=1; p.kill(); p.wait()
        time.sleep(1)
        left=subprocess.run(['pgrep','-xf','sleep 98765'],capture_output=True,text=True).stdout.split()
        dogs=subprocess.run(['pgrep','-f','rustfmt-watchdog'],capture_output=True,text=True).stdout.split()
        print(f"KILLS {label} {sig.name}: rustfmt started {len(open('/tmp/k/started').read().split())}/400, left {len(left)}, watchdogs {len(dogs)}, ignored the signal {survived}",flush=True)
        for i in left+dogs:
            try: os.kill(int(i),9)
            except OSError: pass
loop(*sys.argv[1:])
PY
bin() { cargo test -p cargo-rullst --lib --no-run --message-format=json 2>/dev/null | grep -o '"executable":"[^"]*"' | tail -1 | cut -d'"' -f4; }
T=generators::rustfmt::tests::stubs::interrupted_generator
timeout 1200 python3 /tmp/k/kill.py new "$(bin)" $T
git worktree add -q /tmp/old 4d2d1b61b && cd /tmp/old && CARGO_TARGET_DIR=/tmp/oldt timeout 1200 python3 /tmp/k/kill.py before "$(CARGO_TARGET_DIR=/tmp/oldt bin)" $T
true
