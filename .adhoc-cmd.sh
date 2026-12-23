REV_OUT=/tmp/head.txt cargo test -p rullst-nexus --test rev_diff 2>&1 | grep -E "^test |^error|panicked|-->" ; git checkout -q bebd30ca1dce374e4d7915a011df92a82314412c -- rullst-nexus/src rullst-core/src; rm -f rullst-nexus/src/nexus/crud/masked.rs; echo "=== BASE nexus and core src"; (REV_OUT=/tmp/base.txt cargo test -p rullst-nexus --test rev_diff 2>&1 || true) | grep -E "^test |^error|panicked|-->"; wc /tmp/head.txt /tmp/base.txt; if cmp /tmp/head.txt /tmp/base.txt; then echo IDENTICAL; fi; python3 -c "
a=open(\"/tmp/head.txt\").read();b=open(\"/tmp/base.txt\").read()
i=next((k for k,(x,y) in enumerate(zip(a,b)) if x!=y),None)
print(i, a[i-80:i+60] if i else \"\", b[i-80:i+60] if i else \"\")"; echo DONE
