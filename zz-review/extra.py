# In-use checks, a real full disk, a read-only directory, real concurrency.
import glob, hashlib, os, random, shutil, sqlite3, subprocess, sys, time
BIN, WORK = sys.argv[1:3]
def run(*a, env=None): return subprocess.run([BIN, *a], env={**os.environ, **(env or {})}, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, timeout=60).stdout.strip()[:260]
def files(d): return {n: (os.path.getsize(f"{d}/{n}"), hashlib.sha256(open(f"{d}/{n}", "rb").read()).hexdigest()[:8]) for n in sorted(os.listdir(d)) if os.path.isfile(f"{d}/{n}")}
def fresh(name): d = f"{WORK}/x-{name}"; shutil.rmtree(d, ignore_errors=True); os.makedirs(d); return d
def content(path):
    try:
        c = sqlite3.connect(f"file:{path}?mode=rw", uri=True); return dict(c.execute("SELECT v, COUNT(*) FROM t GROUP BY v").fetchall())
    except Exception as e: return str(e)
os.makedirs(WORK, exist_ok=True)
c = sqlite3.connect(f"{WORK}/source.db", isolation_level=None); c.execute("PRAGMA journal_mode=WAL"); c.execute("CREATE TABLE t (id INTEGER PRIMARY KEY, v TEXT)")
c.execute("INSERT INTO t (v) VALUES ('new')"); c.close(); run("backup", WORK, f"{WORK}/source.db")

print("== an application inside its first transaction (rollback mode)")
for keep in ("keep", "nokeep"):
    d = fresh("first"); t = f"{d}/app.db"; app = sqlite3.connect(t, isolation_level=None)
    app.execute("BEGIN IMMEDIATE"); app.execute("CREATE TABLE t (id INTEGER PRIMARY KEY, v TEXT)"); app.execute("INSERT INTO t (v) VALUES ('app')")
    before = {n: s for n, (s, _) in files(d).items()}
    out = run("restore", WORK, t, f"overwrite,stopped,{keep}")
    try: app.execute("COMMIT"); committed = "application committed"
    except Exception as e: committed = f"application failed: {e}"
    app.close(); print(f"  {keep}: before {before}; restore: {out.replace(d, '')}; {committed}; now {content(t)}; files {list(files(d))}")

print("== a running WAL application whose database file was emptied behind its back")
for keep in ("keep", "nokeep"):
    d = fresh("emptied"); t = f"{d}/app.db"; app = sqlite3.connect(t, isolation_level=None)
    app.execute("PRAGMA journal_mode=WAL"); app.execute("PRAGMA wal_autocheckpoint=0"); app.execute("CREATE TABLE t (id INTEGER PRIMARY KEY, v TEXT)"); app.execute("INSERT INTO t (v) VALUES ('app')")
    os.truncate(t, 0); before = files(d); out = run("restore", WORK, t, f"overwrite,stopped,{keep}"); after = files(d)
    print(f"  {keep}: restore: {out.replace(d, '')}; -wal there {'app.db-wal' in after} same {before.get('app.db-wal') == after.get('app.db-wal')}; files {list(after)}"); app.close()

print("== a running WAL application")
d = fresh("inuse"); t = f"{d}/app.db"; app = sqlite3.connect(t, isolation_level=None)
app.execute("PRAGMA journal_mode=WAL"); app.execute("CREATE TABLE t (id INTEGER PRIMARY KEY, v TEXT)"); app.execute("INSERT INTO t (v) VALUES ('app')")
before = files(d); out = run("restore", WORK, t, "overwrite,stopped,keep"); print(f"  {out.replace(d, '')}; unchanged {before == files(d)}"); app.close()

print("== a real 40 MB disk: 1 MB database, 25 MB -wal")
d = f"{WORK}/disk"; os.makedirs(d, exist_ok=True); subprocess.run(["sudo", "mount", "-t", "tmpfs", "-o", f"size=40m,uid={os.getuid()},mode=700", "tmpfs", d], check=True)
for damaged in (False, True):
    for n in os.listdir(d): os.remove(f"{d}/{n}")
    live = f"{WORK}/live.db"; [os.remove(live + s) for s in ("", "-wal", "-shm") if os.path.exists(live + s)]
    c = sqlite3.connect(live, isolation_level=None); c.execute("PRAGMA journal_mode=WAL"); c.execute("PRAGMA wal_autocheckpoint=0"); c.execute("CREATE TABLE t (id INTEGER PRIMARY KEY, v TEXT)"); c.execute("INSERT INTO t (v) VALUES ('old')")
    c.execute("CREATE TABLE b (x BLOB)"); c.execute("INSERT INTO b VALUES (randomblob(1000000))"); c.execute("PRAGMA wal_checkpoint(TRUNCATE)"); c.execute("INSERT INTO t (v) VALUES ('oldwal')"); c.execute("INSERT INTO b VALUES (randomblob(25000000))")
    for s in ("", "-wal"): shutil.copy(live + s, f"{d}/app.db{s}")
    c.close()
    if damaged:
        with open(f"{d}/app.db", "r+b") as f: f.write(b"\xaa" * 100)
    before = files(d); out = run("restore", WORK, f"{d}/app.db", "overwrite,stopped,keep")
    print(f"  damaged {damaged}: {out.replace(d, '')}; unchanged {before == files(d)}; files {[(n, s) for n, (s, _) in files(d).items()]}; opens as {content(d + '/app.db') if not damaged else '-'}")
print("== the disk fills during the copy (free space reported wrong)")
for kind in ("healthy", "header", "pages"):
  for size in (9_000_000, 12_000_000, 17_000_000):
    for n in os.listdir(d): os.remove(f"{d}/{n}")
    [os.remove(live + s) for s in ("", "-wal", "-shm") if os.path.exists(live + s)]
    c = sqlite3.connect(live, isolation_level=None); c.execute("PRAGMA journal_mode=WAL"); c.execute("PRAGMA wal_autocheckpoint=0"); c.execute("CREATE TABLE t (id INTEGER PRIMARY KEY, v TEXT)"); c.execute("INSERT INTO t (v) VALUES ('old')")
    c.execute("CREATE TABLE b (x BLOB)"); c.execute("INSERT INTO b VALUES (randomblob(?))", (size,)); c.execute("PRAGMA wal_checkpoint(TRUNCATE)"); c.execute("INSERT INTO t (v) VALUES ('oldwal')"); c.execute("INSERT INTO b VALUES (randomblob(?))", (size,))
    for s in ("", "-wal"): shutil.copy(live + s, f"{d}/app.db{s}")
    c.close()
    if kind != "healthy":
        with open(f"{d}/app.db", "r+b") as f:
            if kind == "pages": f.seek(40960)
            f.write(b"\xaa" * 40960)
    before = files(d); out = run("restore", WORK, f"{d}/app.db", "overwrite,stopped,keep", env={"LD_PRELOAD": "/tmp/shim.so", "SHIM_BIGDISK": "1"})
    print(f"  {kind} 2x{size}: {out.replace(d, '')[:170]}; unchanged {before == files(d)}; files {[(n, s) for n, (s, _) in files(d).items()]}; {content(d + '/app.db') if kind == 'healthy' else ''}")
subprocess.run(["sudo", "umount", d])

print("== a read-only directory")
d = fresh("ro"); t = f"{d}/app.db"; live = f"{WORK}/live2.db"; [os.remove(live + s) for s in ("", "-wal", "-shm") if os.path.exists(live + s)]
c = sqlite3.connect(live, isolation_level=None); c.execute("PRAGMA journal_mode=WAL"); c.execute("PRAGMA wal_autocheckpoint=0"); c.execute("CREATE TABLE t (id INTEGER PRIMARY KEY, v TEXT)"); c.execute("INSERT INTO t (v) VALUES ('old')")
for s in ("", "-wal"): shutil.copy(live + s, t + s); shutil.copy(live + s, f"{WORK}/tpl{s}")
c.close(); before = files(d); os.chmod(d, 0o555); print("  existing:", run("restore", WORK, t, "overwrite,stopped,keep").replace(d, ""), "; unchanged", before == files(d))
os.chmod(d, 0o755); os.remove(t); before = files(d); os.chmod(d, 0o555); print("  missing with a -wal:", run("restore", WORK, t, "none").replace(d, ""), "; unchanged", before == files(d)); os.chmod(d, 0o755)

print("== an empty directory at the target")
d = fresh("dir"); os.mkdir(f"{d}/app.db")
for flags in ("none", "overwrite,stopped,keep"): print(f"  {flags}: {run('restore', WORK, d + '/app.db', flags).replace(d, '')}")
try: sqlite3.connect(f"{d}/app.db").execute("CREATE TABLE x (y)")
except Exception as e: print("  an application:", e)

print("== real concurrency: restores and applications at once, killed at random")
random.seed(5); tally = {}
HERE = os.path.dirname(os.path.abspath(__file__))
for i in range(300):
    d = fresh("race"); t = f"{d}/app.db"; missing = i % 2 == 0
    for s in ("-wal",) if missing else ("", "-wal"): shutil.copy(f"{WORK}/tpl{s}", t + s)
    if missing: open(t + "-journal", "w").write("x")
    ps = [subprocess.Popen([BIN, "restore", WORK, t, "overwrite,stopped"], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True) for _ in range(2)]
    out = f"{d}.app"; [os.remove(f) for f in (out,) if os.path.exists(f)]
    time.sleep(random.random() * 0.02); app = subprocess.Popen([sys.executable, HERE + "/app.py", t, out, "die"])
    if i % 3 == 0: time.sleep(random.random() * 0.012); ps[0].kill()
    results = ["KILLED" if p.wait() < 0 else p.stdout.read().split(" ")[0] for p in ps]; app.wait()
    said = open(out).read().strip().split(":")[0][:40]; now = content(t)
    if isinstance(now, dict): now = "+".join(sorted(now))
    key = ("missing" if missing else "existing", "/".join(sorted(results)), said, now if len(str(now)) < 60 else now[:60], "DIR" if os.path.isdir(t) else ""); tally[key] = tally.get(key, 0) + 1
for key, n in sorted(tally.items()): print(f"  {n:4} {' | '.join(key)}")
