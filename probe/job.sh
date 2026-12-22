set +e
export RUSTC_BOOTSTRAP=0
python3 probe/gen.py || exit 1
rm -f probe/*/examples/_x; for v in old new; do (cd probe/$v/examples; ls | grep -vE "^(c15|c34|d10|d11|d12|e0)" | xargs rm); (cd probe/$v; cargo build -q --examples --keep-going --message-format short > build.log 2>&1); done
for n in $(cd probe/new/examples; ls *.rs | sed 's/[.]rs$//' | grep -E '^(c15|c34|d11|d12|e0)' | grep -v ^z); do for v in old new; do x=$(find probe/$v/target/debug -path "*examples/$n" -type f | head -1)
 if [ -n "$x" ]; then if o=$(timeout 200 $x 2>&1); then r=ok; else r=RUNFAIL; fi; else r=NOCOMPILE; o=$(grep "examples/$n.rs:.*error" probe/$v/build.log | sed 's/^.*rs:[0-9:]* //' | sort -u | cut -c1-170 | head -2); fi
 echo "$n $v $r $(echo "$o" | grep -v RUST_BACK | tail -3 | tr '\n' ' ' | cut -c1-330)"; done; done > res.txt
awk '{k=$1" "$3; if($2=="old"){o=$3;ol=$0}else{ if(o==$3&&$3=="ok"&&NF<4&&split(ol,q," ")<4){same=same" "$1}else{print ol;print $0}}} END{print "BOTH OK:"same}' res.txt
echo "### new warnings"; grep -hE 'warning' probe/new/build.log | grep -v 'generated\|unnecessary braces' | cut -c1-160 | sort > a; grep -hE 'warning' probe/old/build.log | grep -v 'generated\|unnecessary braces' | cut -c1-160 | sort > b; comm -23 a b | head -20

(cd probe/old; cargo run -q --features ap --example d10_floats 2>/dev/null | sed "s/^/OLD ap /")
exit 0
