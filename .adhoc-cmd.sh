grep -m1 'model name' /proc/cpuinfo; git init -q ../b; (cd ../b; git fetch -q --depth 1 https://github.com/Rullst/Rullst main; git checkout -q FETCH_HEAD; cp $OLDPWD/rullst-core/benches/security_baseline_bench.rs rullst-core/benches/); mkdir ../o; for d in . ../b; do (cd $d; cargo bench --locked -p rullst-core --bench security_baseline_bench --no-run --message-format=json | jq -r 'select(.executable != null and .target.name == "security_baseline_bench") | .executable' > /tmp/exe$(basename $(pwd))); done; for i in 1 2 3 4 5; do for d in . ../b; do (cd $d; n=$(basename $(pwd)); cd rullst-core; $(cat /tmp/exe$n) --bench --output-format bencher 'security_stack/(text_cookie|browser_form)' 2>/dev/null | grep '^test' >> /tmp/res$n); done; done; python3 - $(basename $(pwd)) <<'PY'
import re,sys,statistics as s,collections
def r(n):
    d=collections.defaultdict(list)
    for l in open('/tmp/res'+n):
        m=re.match(r'test (\S+) .*?([\d,]+) ns/iter',l); d[m[1]].append(int(m[2].replace(',','')))
    return d
a,b=r('b'),r(sys.argv[1])
for k in a: print(f'{k:48} main {s.median(a[k]):>12,.0f} branch {s.median(b[k]):>12,.0f} {(s.median(b[k])/s.median(a[k])-1)*100:+6.1f}%  runs {a[k]} {b[k]}')
PY
