set +e; bad=0
for f in "" axum actix leptos rullst retry reqwest-middleware axum-session sqlite postgres mysql mock "mock axum" "retry mock" "axum sqlite" "axum postgres mysql"; do
  cargo clippy --locked -q -p rullst-connect --no-default-features --features "$f" --lib -- -D warnings > /tmp/o 2>&1 && echo "lib [$f] ok" || { echo "lib [$f] FAIL"; grep -m3 '^error' /tmp/o; bad=1; }
  cargo clippy --locked -q -p rullst-connect --no-default-features --features "$f" --tests -- -D warnings > /tmp/o 2>&1 && echo "tests [$f] ok" || { echo "tests [$f] FAIL"; grep -m3 '^error' /tmp/o; bad=1; }
done
exit $bad
