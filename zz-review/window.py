# An empty database with sidecar files: what an application that starts at any
# step commits, and whether the restore reports success over it.
import json, sys, collections
for name in sys.argv[1:]:
    c = collections.Counter(); at = {}
    for r in json.load(open(name)):
        if not r["mode"].startswith("hook") or not r["scenario"].startswith("empty"): continue
        lost = r["result"] == "OK" and "COMMITTED" in r["app"] and "app" not in r["main"] and not any("app" in x for x in r["copies"])
        partly = r["result"] == "OK" and "COMMITTED2" in r["app"] and r["main"].get("app", 0) not in (0, 10)
        k = (r["scenario"], r["mode"], r["result"], "COMMITS LOST" if lost else "PARTLY LOST" if partly else "kept or refused"); c[k] += 1; at.setdefault(k, []).append((r["at"], r["op"].split(" ")[0] + " " + r["op"].split(".")[-1][-14:]))
    print(name)
    for k, n in sorted(c.items()): print("  ", n, k, at[k][:14] if "LOST" in k[3] else "")
