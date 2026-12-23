grep -m1 'model name' /proc/cpuinfo; git init -q ../b; (cd ../b; git fetch -q --depth 1 https://github.com/Rullst/Rullst main; git checkout -q FETCH_HEAD; cp $OLDPWD/rullst-core/benches/waf_bench.rs rullst-core/benches/); mkdir ../o; for d in . ../b; do (cd $d; cargo bench --locked -p rullst-core --bench waf_bench --no-run --message-format=json | jq -r 'select(.executable != null and .target.name == "waf_bench") | .executable' > /tmp/exe$(basename $(pwd))); done; for i in 1 2 3; do for d in . ../b; do (cd $d; n=$(basename $(pwd)); cd rullst-core; $(cat /tmp/exe$n) --bench --output-format bencher waf_body 2>/dev/null | grep '^test' >> /tmp/res$n); done; done; python3 - $(basename $(pwd)) <<'PY'
import re,sys,statistics as s,collections
def r(n):
    d=collections.defaultdict(list)
    for l in open('/tmp/res'+n):
        m=re.match(r'test (\S+) .*?([\d,]+) ns/iter',l); d[m[1]].append(int(m[2].replace(',','')))
    return d
a,b=r('b'),r(sys.argv[1])
for k in a: print(f'{k:48} main {s.median(a[k]):>12,.0f} branch {s.median(b[k]):>12,.0f} {(s.median(b[k])/s.median(a[k])-1)*100:+6.1f}%  runs {a[k]} {b[k]}')
PY
