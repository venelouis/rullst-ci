c() { docker exec db sh -c '$(command -v mariadb || command -v mysql) -uroot -N -B -e "$0" 2>/dev/null' "$1"; }
echo "    -- server"; c "SHOW GLOBAL VARIABLES WHERE Variable_name IN ('max_connections','max_connect_errors','skip_name_resolve','connect_timeout')" | tr '\n\t' ' ='; echo
c "SHOW GLOBAL STATUS WHERE Variable_name IN ('Threads_connected','Max_used_connections','Aborted_connects','Aborted_clients','Connection_errors_max_connections','Connection_errors_peer_address','Connections')" | tr '\n\t' ' ='; echo
c "SELECT ip, host_validated, sum_connect_errors, count_host_blocked_errors, count_handshake_errors FROM performance_schema.host_cache" | sed 's/^/    host_cache /'
c "SHOW PROCESSLIST" | cut -c1-140 | sort | uniq -c | head -20 | sed 's/^/    /'
echo "    -- docker-proxy"; for p in $(pgrep docker-proxy); do echo "    pid $p fds $(sudo ls /proc/$p/fd | wc -l) limit $(sudo grep 'open files' /proc/$p/limits | awk '{print $4}')"; done
sudo ss -tanp | grep docker-proxy | awk '{print $1}' | sort | uniq -c | tr '\n' ' '; echo; ss -s | sed -n 2p
docker logs --tail 4 db 2>&1 | cut -c1-200 | sed 's/^/    log /'
