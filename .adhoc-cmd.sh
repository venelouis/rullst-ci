set +e +o pipefail
sysctl net.ipv4.ip_local_port_range net.ipv4.ip_unprivileged_port_start
snap() { echo "[$1] listen:"; sudo ss -Hltnup | grep -E ':(80|443) '; echo "[$1] local port 443 any state:"; sudo ss -Htanp | awk '$4 ~ /:443$/' | head; }
snap start
cat > c.yaml <<'Y'
services:
  caddy:
    image: caddy:2-alpine
    ports: ["80:80", "443:443", "443:443/udp"]
Y
docker pull -q caddy:2-alpine
for i in 1 2 3 4 5 6; do if docker compose -f c.yaml up -d >o 2>&1; then echo "up $i ok"; else echo "up $i FAILED"; tail -2 o; snap "after $i"; sudo dmesg | tail -3; fi; docker compose -f c.yaml down -v >/dev/null 2>&1; done
snap end
true
