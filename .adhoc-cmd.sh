grep -m1 'model name' /proc/cpuinfo
arms="ac882187a:wa 0777561e2:wb 9c962150b2a957734ee2347f372645fead5ad85d:wc"
git fetch -q --depth 60 https://github.com/Rullst/Rullst main || true
git fetch -q --depth 1 https://github.com/Rullst/Rullst "$(git rev-parse 9c962150b2a957734ee2347f372645fead5ad85d 2>/dev/null || echo 9c962150b2a957734ee2347f372645fead5ad85d)" 2>/dev/null || true
for a in $arms; do c=${a%%:*}; d=${a##*:}
  git worktree add -q --detach ../$d $c 2>/dev/null || { echo "no commit $c"; continue; }
  (cd ../$d && cargo bench --locked -p rullst-core --bench waf_bench --no-run --message-format=json 2>/dev/null | jq -r 'select(.executable != null and .target.name=="waf_bench")|.executable' > /tmp/exe-$d; echo "$d $c $(cat /tmp/exe-$d)")
done
for i in 1 2 3; do for a in $arms; do d=${a##*:}; [ -s /tmp/exe-$d ] || continue
  (cd ../$d/rullst-core && $(cat /tmp/exe-$d) --bench --output-format bencher 2>/dev/null | grep '^test' >> /tmp/res-$d); done; done
python3 - <<'PY'
import re,os,statistics as s
r={}
for d in ('wa','wb','wc'):
    if not os.path.exists('/tmp/res-'+d): continue
    r[d]={}
    for l in open('/tmp/res-'+d):
        m=re.match(r'test (\S+)\s.*?([\d,]+) ns/iter',l)
        if m: r[d].setdefault(m[1],[]).append(int(m[2].replace(',','')))
ref='reference/fnv_table_1mib'
for k in r['wa']:
    print(k,' | '.join(f"{d} {s.median(r[d][k]):,.0f} ns ratio {s.median(r[d][k])/s.median(r[d][ref]):.3f} {r[d][k]}" for d in r if k in r[d]))
PY
