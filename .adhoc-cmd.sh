cargo clippy -p rullst-connect --example discord_live_check --features axum -- -D warnings 2>&1 | tail -30
cargo build --release -p rullst-connect --example discord_live_check --features axum 2>&1 | tail -2
mkdir -p out && cp target/release/examples/discord_live_check out/ && strip out/discord_live_check
echo "== invented application against the real Discord"
LOGIN_CHECK_ID=123456789012345678 LOGIN_CHECK_SECRET=not-a-secret timeout 60 out/discord_live_check && echo "exit 0" || echo "exit $?"
echo "== offline walk through the three steps"
cargo build -p rullst-connect --example discord_live_check --features axum,mock 2>&1 | tail -1
LOGIN_CHECK_ID=mock_id LOGIN_CHECK_SECRET=mock_secret target/debug/examples/discord_live_check > walk.txt 2>&1 & P=$!
sleep 4
curl -s http://localhost:3000/ | grep -o 'Passo [0-9] de 3' || true
for i in 1 2; do rm -f jar; curl -s -L -c jar -b jar http://localhost:3000/auth/discord | grep -oE '<h2>[^<]*|Passo [0-9] de 3' || true; done
rm -f jar; loc=$(curl -s -c jar -o /dev/null -w '%{redirect_url}' http://localhost:3000/auth/discord); st=$(echo "$loc" | grep -oE 'state=[^&]*')
curl -s -b jar "http://localhost:3000/auth/discord/callback?error=access_denied&$st" | grep -oE '<h2>[^<]*' || true
wait $P && echo "exit 0" || echo "exit $?"
cat walk.txt
