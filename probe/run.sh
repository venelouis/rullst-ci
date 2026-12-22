python3 probe/gen.py
for ex in rullst-core/examples/*_[cn][0-9]*.rs; do n=$(basename $ex .rs); echo "$n"; done > names
cargo build -q -p rullst-core --examples --keep-going --message-format short > build.log 2>&1 || true
while read -r n; do
  if [ -x target/debug/examples/$n ]; then if out=$(timeout 60 target/debug/examples/$n 2>&1); then r=ok; else r="RUNFAIL"; fi; else r=NOCOMPILE; out=; fi
  d=$(grep "examples/$n.rs:" build.log | sed "s/^.*rs:[0-9:]* //" | sort -u | cut -c1-230 | head -3)
  echo "== $n: $r $(echo "$out"|tail -4|tr '\n' ' '|cut -c1-300)"; [ -z "$d" ] || echo "$d"
done < names
