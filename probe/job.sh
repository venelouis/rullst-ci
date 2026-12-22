set +e
python3 probe/gen.py || exit 1
rm -f probe/*/examples/z{bench,alt}.rs; cp probe/f32.rs probe/new/examples/yf32.rs
for v in old new; do (cd probe/$v; cargo build -q --examples --keep-going --message-format short > build.log 2>&1); done
for n in $(cd probe/new/examples; ls *.rs | sed 's/[.]rs$//' | grep -v '^y'); do for v in old new; do x=$(find probe/$v/target/debug -path "*examples/$n" -type f | head -1)
 if [ -n "$x" ]; then if o=$(timeout 200 $x 2>&1); then r=ok; else r=RUNFAIL; fi; else r=NOCOMPILE; o=$(grep "examples/$n.rs:.*error" probe/$v/build.log | sed 's/^.*rs:[0-9:]* //' | sort -u | cut -c1-110 | head -2); fi
 echo "$n $v $r $(echo "$o" | grep -v RUST_BACK | tail -2 | tr '\n' ' ' | cut -c1-230)"; done; done > res.txt
echo "### regressions (old ok, new not)"; awk '$2=="old"{o=$3} $2=="new"&&o=="ok"&&$3!="ok"' res.txt
echo "### new not ok, old not ok"; awk '$2=="old"{o=$3} $2=="new"&&o!="ok"&&$3!="ok"&&$1!~/^zr/' res.txt
echo "### self (must not compile)"; awk '$1~/^zr/&&$2=="new"{print $1,$3,substr($0,index($0,$4),70)}' res.txt
echo "### new ok"; awk '$2=="new"&&$3=="ok"{printf "%s ",$1}' res.txt; echo
(cd probe/new; cargo run -q --release --example yf32 2>&1 | tail -2)
echo "### mail/telemetry"
for v in old new; do d=probe/mail_$v; mkdir -p $d/src; cp -r probe/mail_t/tests $d/; echo > $d/src/lib.rs
 if [ $v = old ]; then m='"=13.0.0"'; c='"=13.0.0"'; else m='{path="../../rullst-mail"}'; c='{path="../../rullst-core"}'; fi
 printf '[package]\nname="m"\nversion="0.0.0"\nedition="2024"\n[workspace]\n[dependencies]\nrullst-mail=%s\nrullst-core=%s\ntokio={version="1",features=["full"]}\ntracing="0.1"\ntracing-subscriber="0.3"\n' "$m" "$c" > $d/Cargo.toml
 (cd $d; cargo test -q --no-run 2>&1 | grep -E '^error' ; echo "$v captured run:"; cargo test -q > o 2> e; grep -h 'MAIL LOGGED\|AUDITOR' o e | cut -c1-90; echo "$v nocapture:"; cargo test -q -- --nocapture > o 2> e; grep -A1 -B1 'MAIL LOGGED' o | sed 's/[0-9]\{4\}-[^ ]*/TIME/' | md5sum; grep -A1 -B1 AUDITOR e | md5sum); done
cargo test -q -p rullst-core --test closed_stdout 2>&1 | grep 'test result'; cargo test -q -p rullst-mail --test log_driver_closed_stdout 2>&1 | grep 'test result'
exit 0
