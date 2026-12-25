docker pull -q mysql:8.0 >/dev/null; uname -r; sysctl net.ipv4.tcp_tw_reuse
ports() { ss -Htan state time-wait | awk '{n=split($3,a,":"); p=a[n]; if(p>=32768){t++; if(p%2)o++; if(p<33000)l++}} END{print "TIME_WAIT "t+0", odd "o+0", below 33000: "l+0}'; }
try() { since=$(date '+%Y-%m-%d %H:%M:%S'); bad=0; for i in $(seq 8); do id=$(docker run -d -P -e MYSQL_ALLOW_EMPTY_PASSWORD=1 mysql:8.0 2>e.txt) || { bad=$((bad+1)); grep -o "failed to bind.*" e.txt | head -1; }; docker ps -aq | xargs -r docker rm -f >/dev/null; done
  sudo journalctl -u docker --since "$since" --no-pager | grep "Failed to allocate port" > w.txt; echo "$1: $bad of 8 containers failed; $(wc -l < w.txt) retries; ports $(grep -o '0.0.0.0:[0-9]*\|\]:[0-9]*' w.txt | sed 's/.*://' | sort -n | uniq | tr '\n' ' ' | cut -c1-200)"; }
for range in "" "32768-39999" "" "32768-39999"; do
  sudo sysctl -qw net.ipv4.ip_local_reserved_ports="$range"; sleep 65
  for n in 0 9000 20000; do python3 .c.py $n; ports; try "reserved [$range] after $n"; done
done
# does Docker follow a changed range?
sudo sysctl -w net.ipv4.ip_local_reserved_ports="" net.ipv4.ip_local_port_range="40000 60999"; id=$(docker run -d -P -e MYSQL_ALLOW_EMPTY_PASSWORD=1 mysql:8.0); docker port $id; exit 0
