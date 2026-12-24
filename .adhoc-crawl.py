"""Fetch the pages of a running generated application and store them."""
import http.cookiejar, pathlib, re, sys, urllib.parse, urllib.request
base, out = sys.argv[1], pathlib.Path(sys.argv[2]); out.mkdir(parents=True, exist_ok=True)
jar = http.cookiejar.CookieJar(); op = urllib.request.build_opener(urllib.request.HTTPCookieProcessor(jar))
def get(path, data=None):
    try: r = op.open(urllib.request.Request(base + path, data=data), timeout=30)
    except urllib.error.HTTPError as e: r = e
    except Exception as e: print("fail", path, e); return ""
    b = r.read(); n = re.sub(r"[^A-Za-z0-9.]+", "_", ("POST" if data else "GET") + path)[:120]
    (out / n).write_bytes((r.headers.get("content-type", "") + "\n").encode() + str(r.headers).encode() + b"\n\n" + b)
    print(r.status, r.headers.get("content-type"), len(b), path, r.geturl()); return b.decode("utf-8", "replace")
seen, todo = set(), ["/", "/pricing", "/login", "/register", "/password/forgot", "/password/reset?token=" + "ab12" * 16, "/docs", "/openapi.json", "/missing"]
def walk(limit=150):
    while todo and len(seen) < limit:
        p = todo.pop(0)
        if p in seen: continue
        seen.add(p); body = get(p)
        for m in re.findall(r'(?:href|src|action|hx-get)=["\']([^"\'#]+)', body):
            m = urllib.parse.urljoin(p, m.replace("&amp;", "&"))
            if m.startswith("/") and "logout" not in m: todo.append(m)
walk()
page = get("/register"); t = re.search(r'name="_token"[^>]*value="([^"]+)"|value="([^"]+)"[^>]*name="_token"', page)
if t:
    tok = t.group(1) or t.group(2)
    get("/register", urllib.parse.urlencode({"_token": tok, "name": "Ana Test", "email": "ana@example.com", "password": "Correct-Horse-9-battery"}).encode())
    seen.clear(); todo[:] = ["/dashboard", "/sessions", "/reports/billing", "/password/change", "/nexus", "/studio", "/pricing"]; walk()
