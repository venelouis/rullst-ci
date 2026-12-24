# An application that starts during the restore: creates the database when it
# is missing, writes five rows in WAL mode, and stays open or dies.
import os, sqlite3, sys, time
target, out, how = sys.argv[1:4]
def say(text):
    with open(out, "a") as f: f.write(text + "\n")
if how == "stay" and os.fork():  # a process of its own: a fork would keep no lock
    for _ in range(1000):
        if os.path.exists(out) and open(out).read().endswith("\n"): break
        time.sleep(0.005)
    os._exit(0)
if how == "stay":
    os.setsid(); null = os.open(os.devnull, os.O_RDWR); [os.dup2(null, fd) for fd in (0, 1, 2)]
try:
    c = sqlite3.connect(target, timeout=0.2, isolation_level=None)
    c.execute("PRAGMA journal_mode=WAL"); c.execute("PRAGMA wal_autocheckpoint=0")
    c.execute("CREATE TABLE IF NOT EXISTS t (id INTEGER PRIMARY KEY, v TEXT)")
    c.execute("BEGIN IMMEDIATE")
    for _ in range(5): c.execute("INSERT INTO t (v) VALUES ('app')")
    c.execute("COMMIT"); say("COMMITTED")
except Exception as error:
    say(f"ERR {error}"); os._exit(0)
if how == "die": os._exit(0)
for _ in range(3000):
    if os.path.exists(out + ".stop"): break
    time.sleep(0.01)
try:
    c.execute("BEGIN IMMEDIATE")
    for _ in range(5): c.execute("INSERT INTO t (v) VALUES ('app')")
    c.execute("COMMIT"); say("COMMITTED2"); c.close()
except Exception as error: say(f"ERR2 {error}")
say("DONE"); os._exit(0)
