set +e
export CARGO_PROFILE_DEV_DEBUG=0; M=$2; cp .diag.sh /tmp/diag.sh; cd /tmp; cp diag.sh /tmp/x.sh
R=$OLDPWD; cd $R
for v in ac882187a v13.1.0-rc.1; do git worktree add -q --detach /tmp/$v $v || { git fetch -q https://github.com/Rullst/Rullst.git tag v13.1.0-rc.1; git worktree add -q --detach /tmp/$v $v; }; mkdir -p /tmp/$v/rullst-orm/examples; cp rullst-orm/examples/zz_proxy.rs /tmp/$v/rullst-orm/examples/
(cd /tmp/$v; git log --oneline -1; CARGO_TARGET_DIR=/tmp/t-$v cargo build -q --locked -p rullst-orm --features drivers-all --example zz_proxy 2>&1 | grep -E "^error" -A9); done
cd /tmp; docker pull -q $1; H=$(hostname -I | awk '{print $1}')
# The default range and a full table of closed connections would limit the probe itself.
sudo sysctl -w net.ipv4.ip_local_port_range="10000 65000" >/dev/null
start() { docker rm -f db >/dev/null 2>&1; docker run -q -d --name db -e MARIADB_ALLOW_EMPTY_ROOT_PASSWORD=1 -e MARIADB_DATABASE=load -e MYSQL_ALLOW_EMPTY_PASSWORD=1 -e MYSQL_ROOT_HOST=% -e MYSQL_DATABASE=load -p 3301:3306 $1 >/dev/null; sleep 30; IP=$(docker inspect -f '{{range .NetworkSettings.Networks}}{{.IPAddress}}{{end}}' db); }
start $1; echo "defaults:"; bash diag.sh
one() { v=$1; r=$2; case $r in published) A=127.0.0.1:3301;; container) A=$IP:3306;; hostip) A=$H:3301;; esac
MODE=$M WAY=$3 URL=mysql://root@$A/load OTHER=mysql://root@$IP:3306/load timeout -k 5 420 /tmp/t-$v/debug/examples/zz_proxy 2>&1 | cut -c1-420 || echo "exit $?"; }
if [ $M = heavy ]; then for r in published container hostip; do for v in ac882187a v13.1.0-rc.1; do start $1; echo "#### $v through $r"; for i in 1 2 3; do for w in select tx; do one $v $r $w; done; done; done; done
else for v in ac882187a v13.1.0-rc.1; do for r in published container; do start $1; echo "#### $v through $r"; for w in select tx; do for i in 1 2; do one $v $r $w; done; done; done; done; fi; exit 0
