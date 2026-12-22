set +e
export RUSTC_BOOTSTRAP=0
python3 probe/gen.py || exit 1
for v in old new; do (cd probe/$v; cargo build -q --examples --keep-going --message-format short > build.log 2>&1); done
for n in $(cd probe/new/examples; ls *.rs | sed 's/.rs//' | grep -v ^z); do for v in old new; do x=$(find probe/$v/target/debug -path "*examples/$n" -type f | head -1)
 if [ -n "$x" ]; then if o=$(timeout 200 $x 2>&1); then r=ok; else r=RUNFAIL; fi; else r=NOCOMPILE; o=$(grep "examples/$n.rs:.*error" probe/$v/build.log | sed 's/^.*rs:[0-9:]* //' | sort -u | cut -c1-170 | head -2); fi
 echo "$n $v $r $(echo "$o" | grep -v RUST_BACK | tail -3 | tr '\n' ' ' | cut -c1-330)"; done; done > res.txt
awk '{k=$1" "$3; if($2=="old"){o=$3;ol=$0}else{ if(o==$3&&$3=="ok"&&NF<4&&split(ol,q," ")<4){same=same" "$1}else{print ol;print $0}}} END{print "BOTH OK:"same}' res.txt
echo "### new warnings"; grep -hE 'warning' probe/new/build.log | grep -v 'generated\|unnecessary braces' | cut -c1-160 | sort > a; grep -hE 'warning' probe/old/build.log | grep -v 'generated\|unnecessary braces' | cut -c1-160 | sort > b; comm -23 a b | head -20
for f in ap fr po ap,fr,po; do (cd probe/new; cargo run -q --features $f --example d10_floats 2>/dev/null | sed "s/^/$f /"; cargo run -q --features $f --example d23_hashmap_arg 2>/dev/null); done
echo "### bench"; for v in old new; do (cd probe/$v; cargo build -q --release --examples --keep-going >/dev/null 2>&1); done
for i in 1 2 3; do for v in old new; do $(find probe/$v/target/release -path '*examples/zbench' -type f | head -1) | sed "s/^/$v /"; done; done
$(find probe/new/target/release -path '*examples/zalt' -type f | head -1)
exit 0
