import collections, glob, hashlib, json, os, shutil, sqlite3, subprocess, sys, time
from concurrent.futures import ThreadPoolExecutor
BIN, SHIM, WORK = sys.argv[1:4]
MODES = sys.argv[4].split(",")
HERE = os.path.dirname(os.path.abspath(__file__))
SIDE = ["-wal", "-shm", "-journal"]

def run(*args, env=None):
    e = dict(os.environ); e.update(env or {})
    return subprocess.run([BIN, *args], env=e, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, timeout=60)

def rows(c): return collections.Counter(v for (v,) in c.execute("SELECT v FROM t"))
def new_db(path, mode):
    c = sqlite3.connect(path, isolation_level=None); c.execute(f"PRAGMA journal_mode={mode}")
    c.execute("CREATE TABLE t (id INTEGER PRIMARY KEY, v TEXT)"); return c
def fill(c, tag, n):
    c.execute("BEGIN")
    for _ in range(n): c.execute("INSERT INTO t (v) VALUES (?)", (tag,))
    c.execute("COMMIT")

def setup(root):
    shutil.rmtree(root, ignore_errors=True); os.makedirs(root)
    c = new_db(f"{root}/source.db", "WAL"); fill(c, "new", 300); c.close()
    print(run("backup", root, f"{root}/source.db").stdout.strip()[:200])

def wal_db(target):
    live = target + ".live"
    c = new_db(live, "WAL"); c.execute("PRAGMA wal_autocheckpoint=0"); fill(c, "base", 100)
    c.execute("PRAGMA wal_checkpoint(TRUNCATE)"); fill(c, "wal", 400)
    for s in ["", "-wal", "-shm"]: shutil.copy(live + s, target + s)
    c.close(); os.remove(live)
def hot_db(target):
    live = target + ".live"
    c = new_db(live, "DELETE"); fill(c, "base", 3000); c.execute("PRAGMA cache_size=2")
    c.execute("BEGIN"); c.execute("UPDATE t SET v='dirty'")
    for s in ["", "-journal"]: shutil.copy(live + s, target + s)
    c.execute("ROLLBACK"); c.close(); os.remove(live)
def damage(target, how):
    wal_db(target); data = bytearray(open(target, "rb").read())
    if how == "header": data[:100] = b"\xaa" * 100
    if how == "pages": data[4096:] = b"\xaa" * (len(data) - 4096)
    if how == "empty": data = b""
    open(target, "wb").write(data)
    if how == "pages":  # a -wal without those pages
        pass
def pages_db(target):
    live = target + ".live"
    c = new_db(live, "WAL"); c.execute("CREATE TABLE p (b BLOB)"); c.execute("INSERT INTO p VALUES (randomblob(60000))")
    c.execute("PRAGMA wal_checkpoint(TRUNCATE)"); c.execute("PRAGMA wal_autocheckpoint=0"); fill(c, "wal", 5)
    for s in ["", "-wal", "-shm"]: shutil.copy(live + s, target + s)
    c.close(); os.remove(live)
    data = bytearray(open(target, "rb").read()); data[4096:] = b"\xaa" * (len(data) - 4096); open(target, "wb").write(data)
def hot_pages(target):
    hot_db(target); data = bytearray(open(target, "rb").read()); data[8192:20480] = b"\xaa" * 12288; open(target, "wb").write(data)
def leftovers(target):
    wal_db(target); os.remove(target); open(target + "-journal", "wb").write(b"old journal")

OLD = {"wal": {"base": 100, "wal": 400}, "hot": {"base": 3000}}
SCENARIOS = {
  "wal_keep": (wal_db, "overwrite,keep,stopped", OLD["wal"]),
  "wal_nokeep": (wal_db, "overwrite,stopped", OLD["wal"]),
  "hot_keep": (hot_db, "overwrite,keep,stopped", OLD["hot"]),
  "hot_nokeep": (hot_db, "overwrite,stopped", OLD["hot"]),
  "header_keep": (lambda t: damage(t, "header"), "overwrite,keep,stopped", "bytes"),
  "header_nokeep": (lambda t: damage(t, "header"), "overwrite,stopped", "bytes"),
  "pages_keep": (pages_db, "overwrite,keep,stopped", "bytes"),
  "pages_nokeep": (pages_db, "overwrite,stopped", "bytes"),
  "empty_keep": (lambda t: damage(t, "empty"), "overwrite,keep,stopped", "bytes"),
  "empty_nokeep": (lambda t: damage(t, "empty"), "overwrite,stopped", "bytes"),
  "hotpages_keep": (hot_pages, "overwrite,keep,stopped", "bytes"),
  "missing_left": (leftovers, "", "bytes"),
  "missing_left_force": (leftovers, "overwrite,keep,stopped", "bytes"),
  "missing_clean": (lambda t: None, "", "bytes"),
}
only = os.environ.get("ONLY")
if only: SCENARIOS = {k: v for k, v in SCENARIOS.items() if k in only.split(",")}

def digest(path):
    return hashlib.sha256(open(path, "rb").read()).hexdigest() if os.path.isfile(path) else "DIR"
def files(d): return {n: digest(os.path.join(d, n)) for n in sorted(os.listdir(d))}
def opened(d, expected):
    """What an application that opens the database reads."""
    target = d + "/app.db"
    if not os.path.exists(target): return "NONE"
    if os.path.isdir(target): return "DIR"
    try:
        c = sqlite3.connect(f"file:{target}?mode=rw", uri=True, timeout=1)
        check = c.execute("PRAGMA integrity_check").fetchone()[0]
        if check != "ok": return "CORRUPT"
        found = dict(rows(c)); c.close()
    except Exception as error: return f"ERR({error})"
    if found == {"new": 300}: return "NEW"
    if found == expected: return "OLD"
    if found == {"base": 100}: return "OLD-WITHOUT-WAL"
    return f"OTHER{found}"
def copy(d, suffix):
    shutil.rmtree(d + suffix, ignore_errors=True); shutil.copytree(d, d + suffix); return d + suffix

def fresh(name, tag):
    make = SCENARIOS[name][0]; d = f"{WORK}/{name}-{tag}"
    shutil.rmtree(d, ignore_errors=True); shutil.copytree(f"{WORK}/tpl-{name}", d); return d
def kinds(d, before, expected):
    """(as the application finds it, after the documented steps, original bytes kept somewhere)"""
    now = files(d); target = d + "/app.db"
    naive = opened(copy(d, ".n"), expected)
    if expected == "bytes" and naive != "NEW" and all(now.get(n) == h for n, h in before.items()) and "app.db" in now or (not before.get("app.db") and naive == "NONE" and all(now.get(n) == h for n, h in before.items())): naive = "SAME-BYTES"
    s = copy(d, ".s"); t = s + "/app.db"; steps = naive
    if naive != "NEW":
        if os.path.isdir(t): os.rmdir(t)
        for x in SIDE:
            for old in glob.glob(f"{s}/.rullst-restore-*.old{x}"): os.rename(old, t + x)
        after = files(s)
        steps = "SAME-BYTES" if expected == "bytes" and all(after.get(n) == h for n, h in before.items()) else opened(s, expected)
    kept = all(h in now.values() for n, h in before.items() if not n.endswith("-shm"))
    extra = sorted({("DIR" if os.path.isdir(d + "/" + n) else "") + (".old" if ".old-" in n else ".tmp" if ".tmp" in n else ".partial" if n.endswith(".partial") else ".bak-side" if ".bak-" in n else ".bak" if n.endswith(".bak") else ".partial-side" if ".partial-" in n else n if n in before or n == "app.db" else "app.db-side" if n.startswith("app.db-") else "?" + n) for n in now} - set(before))
    for x in (".n", ".s"): shutil.rmtree(d + x, ignore_errors=True)
    return naive, steps, kept, ",".join(extra)

def one(name, mode, at, op, extra_env=None):
    _, flags, expected = SCENARIOS[name]; d = fresh(name, f"{mode}-{at}"); before = files(d)
    env = {"LD_PRELOAD": SHIM, "SHIM_DIR": d + "/", "SHIM_AT": str(at)}
    env["SHIM_MODE"] = "fail" if mode.startswith("fail") else "hook" if mode.startswith("hook") else mode
    if mode == "fail_eio": env["SHIM_ERR"] = "5"
    if mode == "fail_full": env.update(SHIM_ERR="28", SHIM_FROM="1", SHIM_OPS="write,open,mkdir,link")
    out = f"{d}.app"
    for f in (out, out + ".stop", d + ".cancel"):
        if os.path.exists(f): os.remove(f)
    if mode == "cancel": env["CANCEL_FILE"] = d + ".cancel"
    if mode in ("hook_die", "hook_stay"): env["SHIM_HOOK"] = f"{sys.executable} {HERE}/app.py {d}/app.db {out} {mode[5:]}"
    if mode == "hook_restore": env["SHIM_HOOK"] = f"{BIN} restore {WORK} {d}/app.db {flags or 'none'} > {out} 2>&1"
    r = run("restore", WORK, d + "/app.db", flags or "none", env=env); text = r.stdout.strip()
    app = ""
    if mode.startswith("hook"):
        app = open(out).read().strip() if os.path.exists(out) else "NOT-REACHED"
        if mode == "hook_stay" and "COMMITTED" in app:
            open(out + ".stop", "w").close()
            for _ in range(500):
                app = open(out).read().strip()
                if "DONE" in app: break
                time.sleep(0.01)
    result = "KILLED" if r.returncode == -9 else "ERR" if r.returncode == 1 else "OK" if text.startswith("OK") else text.split("\n")[0][:60]
    state = {"scenario": name, "mode": mode, "at": at, "op": op, "result": result, "text": text.replace(d, "")[:400], "app": app.replace(d, "")[:300]}
    if mode.startswith("hook"):
        target = d + "/app.db"; found = {}
        def count(path):
            try:
                c = sqlite3.connect(f"file:{path}?mode=rw", uri=True, timeout=1); x = dict(rows(c)); ok = c.execute("PRAGMA integrity_check").fetchone()[0]; c.close(); return x if ok == "ok" else {"CORRUPT": 1}
            except Exception as error: return {f"{error}": 1}
        main = count(target) if os.path.isfile(target) else {"DIR" if os.path.isdir(target) else "NONE": 1}
        copies = [count(p) for p in glob.glob(d + "/*.bak")]
        state["main"] = main; state["copies"] = copies; state["left"] = [n for n in os.listdir(d) if n not in before and n != "app.db" and not n.endswith(".bak")]
    else:
        state["naive"], state["steps"], state["kept"], state["extra"] = kinds(d, before, expected)
        baks = glob.glob(d + "/*.bak")
        if result in ("OK", "CANCELLED") and "keep" in flags and before.get("app.db"):
            if len(baks) != 1: state["extra"] += f" COPIES{len(baks)}"
            elif expected == "bytes":
                now = files(d); b = os.path.basename(baks[0])
                state["extra"] += " copy=" + ("bytes" if all(now.get(b + n[6:]) == h for n, h in before.items()) else "DIFFERENT")
            else:
                k = d + ".k"; shutil.rmtree(k, ignore_errors=True); os.makedirs(k)
                for x in [""] + SIDE:
                    if os.path.exists(baks[0] + x): shutil.copy(baks[0] + x, k + "/app.db" + x)
                state["extra"] += " copy=" + opened(k, expected); shutil.rmtree(k)
        if mode == "kill":
            again = run("restore", WORK, d + "/app.db", "overwrite,keep,stopped"); t2 = again.stdout.strip().replace(d, "")
            state["again"] = ("OK " if again.returncode == 0 else t2[:120] + " ") + opened(d, None)
            if glob.glob(d + "/app.db-wal"): state["again"] += " +wal"
    for x in ("", ".app", ".app.stop", ".cancel"):
        shutil.rmtree(d + x, ignore_errors=True) if os.path.isdir(d + x) else os.path.exists(d + x) and os.remove(d + x)
    return state

setup(WORK)
results = []
for name, (make, flags, expected) in SCENARIOS.items():
    tpl = f"{WORK}/tpl-{name}"; shutil.rmtree(tpl, ignore_errors=True); os.makedirs(tpl); make(tpl + "/app.db")
    d = fresh(name, "count"); log = d + ".log"
    if os.path.exists(log): os.remove(log)
    r = run("restore", WORK, d + "/app.db", flags or "none", env={"LD_PRELOAD": SHIM, "SHIM_DIR": d + "/", "SHIM_LOG": log})
    steps = [l.split(" ", 2) for l in open(log).read().splitlines()]
    print(f"== {name}: {len(steps)} steps, {r.stdout.strip().replace(d, '')[:90]} -> {opened(d, expected)}, {sorted(os.listdir(d))}")
    if os.environ.get("SHOW"): print("\n".join(" ".join(s) for s in steps))
    jobs = [(name, m, int(n), f"{op} {path}") for m in MODES for n, op, path in steps]
    with ThreadPoolExecutor(4) as pool: results += list(pool.map(lambda j: one(*j), jobs))
json.dump(results, open(sys.argv[5], "w"))
for mode in MODES:
    groups = collections.OrderedDict()
    for r in results:
        if r["mode"] != mode: continue
        if mode.startswith("hook"):
            app = "APP " + ("+".join(l.split(":")[0].split(" ")[0] for l in r["app"].splitlines()) if mode != "hook_restore" else r["app"][:70].split(" copy")[0])
            key = (r["scenario"], r["result"], app, "main " + json.dumps(r["main"])[:80], "copies " + json.dumps(r["copies"])[:80], "left " + ",".join(sorted("." + n.split(".")[-1] if n.startswith(".") else n for n in r["left"])))
        else: key = (r["scenario"], r["result"], "naive " + r["naive"], "steps " + r["steps"], "kept " + str(r["kept"]), "extra " + r["extra"], "again " + r.get("again", ""))
        groups.setdefault(key, []).append(r)
    print(f"\n##### {mode}")
    for key, rs in groups.items(): print(f"{len(rs):4}  {' | '.join(key)}   at {rs[0]['at']} [{rs[0]['op'][:60]}] {rs[0]['text'][:150] if rs[0]['result'] == 'ERR' else ''}")
