export CARGO_PROFILE_DEV_DEBUG=0 RULLST_REQUIRE_TESTCONTAINERS=true
for t in 8.0 8.4; do docker pull -q mysql:$t; done
cargo test -q --locked -p rullst-ai --features sql-memory --test sql_chat_memory_mysql --no-run 2>&1 | grep -E "^error" -A9
( while :; do echo "@ $(date +%s.%N)"; ss -Htanp; sleep 0.1; done > /tmp/socks.txt 2>/dev/null ) &
docker events --filter event=start --format '{{.TimeNano}} {{.Actor.Attributes.image}}' > /tmp/events.txt &
bad=0
for i in $(seq 25); do
  : > /tmp/socks.txt
  cargo test -q --locked -p rullst-ai --features sql-memory --test sql_chat_memory_mysql -- --test-threads=1 > o.txt 2>&1; s=$?
  if [ $s != 0 ]; then bad=$((bad+1)); p=$(grep -o "failed to bind host port [^ ]*" o.txt | head -1 | sed 's/.*:\([0-9]*\).*/\1/'); echo "round $i FAILED port $p"; grep -o "failed to bind.*" o.txt | head -2
    echo "who held it (state, local, peer, process: samples)"; grep -E "[0-9.\]*:]:$p +|:$p " /tmp/socks.txt | awk '{print $1,$4,$5,$6}' | sort | uniq -c | sort -rn | head -8
    echo "sockets on ports $((p-12))..$((p+3)):"; awk -v p=$p '$1!="@"{n=split($4,a,":"); q=a[n]; if(q>=p-12&&q<=p+3) print q,$1,$5}' /tmp/socks.txt | sort | uniq -c | head -30
  else echo "round $i ok"; fi
  echo "   max TIME_WAIT per sample $(awk '$1=="@"{if(n>m)m=n;n=0} $1=="TIME-WAIT"{n++} END{print m+0}' /tmp/socks.txt)"
done
echo "failed $bad of 25"; sudo journalctl -u docker --no-pager 2>/dev/null | grep -iE "bind|port" | tail -8 | cut -c1-300; exit 0
