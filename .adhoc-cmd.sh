R=$PWD
git worktree add -q ../base ac882187a
cp -r rullst-ai/examples ../base/rullst-ai/; cp -r rullst-security/examples ../base/rullst-security/; cp rullst-ai/tests/guardrail_off_worker.rs ../base/rullst-ai/tests/
cargo fetch -q
find ~/.cargo/registry/src $R/docs $R/rullst-ai $R/rullst-security $R/cargo-rullst $R/CHANGELOG.md -type f \( -name '*.md' -o -name '*.rs' -o -name '*.txt' -o -name '*.json' -o -name '*.html' \) -not -path '*/target/*' | sort > ../all
awk 'NR%7==0' ../all | shuf -n 14000 --random-source=<(yes) > ../a; grep -v '\.rs$' ../all >> ../a; for f in $(cat ../all); do s=$(stat -c %s $f); [ $s -gt 65000 ] && [ $s -lt 1048576 ] && echo $f; done | head -2500 >> ../a; sort -u ../a -o ../a; wc -l ../a
for v in base new; do d=$R; [ $v = base ] && d=$R/../base; cd $d; for c in rullst-ai rullst-security; do CARGO_TARGET_DIR=$R/../t-$v cargo build --release -q --example zz_corpus -p $c; $R/../t-$v/release/examples/zz_corpus < $R/../a > $R/../$c-$v.txt; done; cd $R; done
for c in rullst-ai rullst-security; do cmp ../$c-base.txt ../$c-new.txt && echo "$c identical: $(wc -l < ../$c-new.txt)"; done
awk '{print ($2>2048), ($3=="Blocked")}' ../rullst-ai-new.txt | sort | uniq -c; awk '$2=="json"||1{print $2,$3}' ../rullst-security-new.txt | sort | uniq -c
awk '$2>65536' ../rullst-ai-new.txt | wc -l
cd ../base; cargo test -p rullst-ai --test guardrail_off_worker 2>&1 | grep -v Compiling | tail -40 || true
