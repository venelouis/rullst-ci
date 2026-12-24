export RULLST_DISABLE_UPDATE_CHECK=true CARGO_TARGET_DIR=$PWD/target
O=/tmp/out; mkdir -p $O/qr $O/src
cargo run -q --release -p rullst-security --example qr_dump -- 3000 > $O/qr/all
cargo build -q --release -p cargo-rullst --bin cargo-rullst
W=/tmp/w; mkdir -p $W
for s in saas blank; do
  ./target/release/cargo-rullst new $W/rev-$s --default --blueprint $s --skip-initial-migration >/dev/null
  (cd $W/rev-$s && $OLDPWD/target/release/cargo-rullst ui add --all >/dev/null 2>&1 || echo "ui add failed for $s")
  cp Cargo.lock $W/rev-$s/Cargo.lock
  python3 .github/dast-generated-app.py registry-patch $W/rev-$s
  cargo build -q --manifest-path $W/rev-$s/Cargo.toml || cargo build --offline --manifest-path $W/rev-$s/Cargo.toml 2>&1 | tail -30
  (cd $W/rev-$s; $OLDPWD/target/debug/rev-$s db:migrate || true; ($OLDPWD/target/debug/rev-$s > /tmp/$s.log 2>&1 &) ; sleep 6)
  python3 .adhoc-crawl.py http://127.0.0.1:3000 $O/pages-$s || true
  tail -5 /tmp/$s.log; pkill -f debug/rev-$s || true; sleep 2
  mkdir -p $O/src/$s; (cd $W/rev-$s; tar cf - --exclude=target --exclude=.git --exclude='*.db*' --exclude='.env' --exclude=Cargo.lock .) | tar xf - -C $O/src/$s
done
cp -r examples/blog $O/src/blog; cp -r examples/lms $O/src/lms
find $O -type f | wc -l; du -sh $O
echo TAR-BEGIN; tar cf - -C /tmp out | xz -9 | base64 -w 1000; echo TAR-END
