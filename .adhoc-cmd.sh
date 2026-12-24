export RULLST_DISABLE_UPDATE_CHECK=true CARGO_TARGET_DIR=$PWD/target T=$PWD
cargo build -q -p cargo-rullst --bin cargo-rullst
P=/tmp/w/rev-pix; mkdir -p /tmp/w
./target/debug/cargo-rullst new $P --default --blueprint blank --skip-initial-migration >/dev/null
cp Cargo.lock $P/Cargo.lock; python3 .github/dast-generated-app.py registry-patch $P
grep -c '^axum' $P/Cargo.toml || echo "no axum dependency in the generated Cargo.toml"
sed -i '/^mod ui;/d' .adhoc-pix/a.rs .adhoc-pix/b.rs
echo "=== A: the snippet as written, in a generated application"
cp .adhoc-pix/a.rs $P/src/main.rs; cargo build -q --manifest-path $P/Cargo.toml 2>&1 | grep -A9 "^error" || echo A-COMPILES
echo "=== A2: as written with axum added as a dependency"
cp $P/Cargo.toml /tmp/Cargo.keep; sed -i 's/^serde_json = .*/&\naxum = "0.8"/' $P/Cargo.toml; cargo build -q --manifest-path $P/Cargo.toml 2>&1 | grep -A9 "^error" || echo A2-COMPILES
cp /tmp/Cargo.keep $P/Cargo.toml
echo "=== B: corrected"
cp .adhoc-pix/b.rs $P/src/main.rs
cargo build --manifest-path $P/Cargo.toml 2>&1 | grep -A9 "^error" || echo B-COMPILES-DEBUG
cargo build --release --manifest-path $P/Cargo.toml 2>&1 | grep -A9 "^error" || echo B-COMPILES-RELEASE
cd $P; grep -v '^RULLST_ENV\|^APP_ENV' .env > .env2 && mv .env2 .env; sed 's/=.*/=…/' .env | grep -v '^#\|^$'
$T/target/debug/rev-pix db:migrate >/dev/null
for m in "development debug" "production release" "staging release"; do set -- $m
  echo "=== RULLST_ENV=$1 ($2)"; RULLST_ENV=$1 $T/target/$2/rev-pix > /tmp/log 2>&1 & sleep 5
  for u in /customer /customer.json /pix /pix.json / /missing; do echo "--- $u"; curl -s -A "Mozilla/5.0" -w ' [%{http_code} %{content_type}]\n' http://127.0.0.1:3000$u | head -c 420 | tr '\n' ' '; echo; done
  curl -s -A "Mozilla/5.0" http://127.0.0.1:3000/pix | grep -oE '<textarea[^>]*>[^<]*' | sed 's/.*>//' > /tmp/got; grep -oP 'const PIX: &str = "\K[^"]+' src/main.rs > /tmp/want; cmp /tmp/got /tmp/want && echo "PIX CODE UNCHANGED"
  tail -4 /tmp/log; pkill -f rev-pix || true; sleep 2
done
echo "=== the setting on, production, same app"
printf '\n[security]\nenable_pii_masking = true\n' >> Rullst.toml
RULLST_ENV=production $T/target/release/rev-pix > /tmp/log 2>&1 & sleep 5
curl -s -A "Mozilla/5.0" http://127.0.0.1:3000/pix | grep -o '<textarea.*'; curl -s -A "Mozilla/5.0" http://127.0.0.1:3000/customer; echo; tail -3 /tmp/log; pkill -f rev-pix || true
