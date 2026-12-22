import subprocess,os,random,time,signal,pty,sys,re
B=sys.argv[1]; T="generators::rustfmt::tests::interrupted_generator"
names=subprocess.run([B,"--list"],capture_output=True,text=True).stdout
T=[l.split(": ")[0] for l in names.splitlines() if "interrupted_generator:" in l][0]
os.makedirs("/tmp/wd",exist_ok=True)
def stub(n,b):
    p=f"/tmp/wd/{n}"; open(p,"w").write("#!/bin/bash\n"+b+"\n"); os.chmod(p,0o755); return p
hung=stub("hung","sleep 9999 & wait"); fast=stub("fast","cat >/dev/null"); 
def left():
    o=subprocess.run(["ps","-eo","pid,pgid,args"],capture_output=True,text=True).stdout
    return [l for l in o.splitlines() if re.search(r"sleep 9999|rustfmt-watchdog|/tmp/wd/",l) and "wd.py" not in l]
def clean():
    for l in left():
        try: os.kill(int(l.split()[0]),9)
        except OSError: pass
for name,st in(("hung",hung),("fast",fast)):
  for sig in(signal.SIGKILL,signal.SIGINT,signal.SIGTERM,signal.SIGQUIT):
    bad=0
    for i in range(80):
        p=subprocess.Popen([B,T,"--exact"],env={**os.environ,"RULLST_TEST_HUNG_RUSTFMT":st},stdout=subprocess.DEVNULL,stderr=subprocess.DEVNULL,start_new_session=True)
        time.sleep(random.random()*0.03); 
        try: os.killpg(p.pid,sig)
        except OSError: pass
        p.wait(); time.sleep(0.12); l=left()
        if l: bad+=1; print("  left",l[:3]) if bad<3 else None; clean()
    print("WD",name,sig.name,"left behind in",bad,"of 80")
for how in("ctrl-c","ctrl-backslash","hangup"):
    pid,fd=pty.fork()
    if pid==0:
        os.environ["RULLST_TEST_HUNG_RUSTFMT"]=hung; os.execv(B,[B,T,"--exact"])
    time.sleep(0.5); before=len(left())
    if how=="ctrl-c": os.write(fd,b"\x03")
    elif how=="ctrl-backslash": os.write(fd,b"\x1c")
    else: os.close(fd)
    time.sleep(0.5); print("WD pty",how,"processes before",before,"after",left()); os.waitpid(pid,0); clean()
for path,label in((os.environ["PATH"],"with sh"),("/nonexistent","without sh")):
    s=time.time(); r=subprocess.run([B,T,"--exact"],env={"PATH":path,"RULLST_TEST_HUNG_RUSTFMT":fast},capture_output=True).returncode
    print("WD fast stub",label,"rc",r,round(time.time()-s,3),"s left",left())
