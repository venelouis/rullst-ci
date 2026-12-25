docker pull -q mysql:8.0 >/dev/null; docker pull -q redis:7.4-alpine >/dev/null
ports() { ss -Htan state time-wait | awk '{n=split($3,a,":"); p=a[n]; if(p>=32768){t++; if(p%2)o++}} END{print "TIME_WAIT "t+0", odd "o+0}'; }
try() { since=$(date '+%Y-%m-%d %H:%M:%S'); bad=0; for i in 1 2 3 4; do id=$(docker run -d -P -e MYSQL_ALLOW_EMPTY_PASSWORD=1 mysql:8.0 2>e.txt) && docker rm -f $id >/dev/null || { bad=$((bad+1)); grep -o "failed to bind.*" e.txt | head -1; }; done
  echo "$1: $bad of 4 containers failed; $(sudo journalctl -u docker --since "$since" --no-pager | grep -c 'Failed to allocate port') retries"; }
docker run -d --name target redis:7.4-alpine >/dev/null; ip=$(docker inspect -f '{{range .NetworkSettings.Networks}} {{.IPAddress}}{{end}}' target | awk '{print $NF}'); echo "container $ip"; [ -n "$ip" ] || exit 1
for range in "" "32768-33767" "" "32768-33767"; do
  sudo sysctl -qw net.ipv4.ip_local_reserved_ports="$range"; sleep 65
  for n in 12000 8000; do python3 .c.py $ip $n; ports; try "reserved [$range], $n more"; done
done; exit 0
