export DB='sqlite' OA='github' NEWARGS='--blueprint saas' G='make:oauth google;make:oauth github;make:mfa;make:privacy --purpose-version v1 --validity-seconds 86400 --tenant-ref main;make:age-gate --minimum-age 18 --policy-version v1 --tenant-ref main --replay-store sqlite;make:chat;make:resource Product;make:pwa'
set +e
export RULLST_DISABLE_UPDATE_CHECK=1 RULLST_UPDATE_CHECK=0 CI=true GIT_PAGER=cat
export CARGO_TARGET_DIR=$RUNNER_TEMP/target
W=$PWD; R=$RUNNER_TEMP/g; L=$R/logs; mkdir -p "$L"
NEW=13.1.0-rc.2
( cd "$W"; git grep -lz '13\.1\.0-rc\.1' -- '*Cargo.toml' '*Cargo.lock' | xargs -0 sed -i "s/13\.1\.0-rc\.1/$NEW/g" )
step(){ local n=$1; shift; local t=$SECONDS; "$@" >"$L/$n.log" 2>&1; local c=$?; echo "STEP $n exit=$c ($((SECONDS-t))s)"; if [ $c != 0 ] || [ -n "$SHOW" ]; then echo "--- $n"; grep -vE '^ *(Compiling|Downloaded|Downloading|Checking|Locking|Adding) ' "$L/$n.log" | tail -${T:-60} | cut -c1-300; echo "---"; fi; return $c; }
case $DB in postgres) docker run -d --name pg -e POSTGRES_PASSWORD=pw -e POSTGRES_DB=app -p 5432:5432 postgres:17 >/dev/null; URL=postgres://postgres:pw@127.0.0.1:5432/app;; mysql) docker run -d --name my -e MYSQL_ROOT_PASSWORD=pw -e MYSQL_DATABASE=app -p 3306:3306 mysql:8.4 >/dev/null; URL=mysql://root:pw@127.0.0.1:3306/app;; esac
CARGO_TARGET_DIR=$RUNNER_TEMP/target-new step build-new cargo build -p cargo-rullst --bin cargo-rullst || exit 1
C=$RUNNER_TEMP/target-new/debug/cargo-rullst
cd "$R"; mkdir -p ~/.cargo; { echo; echo '[patch.crates-io]'; for c in "$W"/rullst*/Cargo.toml; do d=$(dirname "$c"); n=$(sed -n 's/^name = "\(.*\)"/\1/p' "$c" | head -1); echo "$n = { path = \"$d\" }"; done; } >> ${CARGO_HOME:-$HOME/.cargo}/config.toml
step new "$C" new app --default $NEWARGS --skip-initial-migration || exit 1
cd app; git init -q 2>/dev/null; sv(){ git add -A; git -c user.name=R -c user.email=r@e.invalid commit -qm "$1"; }; sv new
[ -n "$URL" ] && { grep -n DATABASE .env .env.example; sed -i "s#^DATABASE_URL=.*#DATABASE_URL=$URL#" .env; }
IFS=';'; i=0; for g in $G; do i=$((i+1)); unset IFS; T=8 SHOW=1 step "gen$i-$(echo $g | tr ' /:' '___' | cut -c1-30)" "$C" $g; git diff --quiet || true; sv "$g"; IFS=';'; done; unset IFS
echo "== tree"; git ls-files | grep -v '^\(static\|assets\)' | tr '\n' ' '; echo; echo "== toml"; cat Cargo.toml Rullst.toml | grep -v '^#' | grep -v '^$'
step build cargo build --bins
B=$CARGO_TARGET_DIR/debug
mkdir -m 700 $R/private
export RULLST_AGE_KEY_HEX=$(openssl rand -hex 32) RULLST_AGE_KEY_ID=k1 RULLST_PRIVACY_FORM_KEY_HEX=$(openssl rand -hex 32)
if [ $DB = postgres ]; then export RULLST_AGE_REPLAY_DATABASE=$URL RULLST_PRIVACY_DATABASE=$URL; step age-init "$B/age-init"; else export RULLST_AGE_REPLAY_DATABASE=$R/private/age.db RULLST_PRIVACY_DATABASE=$R/private/privacy.db; fi
step privacy-init "$B/privacy-init"
step migrate "$B/app" db:migrate
export $(for p in GITHUB GOOGLE MICROSOFT; do echo ${p}_CLIENT_ID=mock_x ${p}_CLIENT_SECRET=mock_x; done)
step build2 cargo build --bin app --features oauth-mock
( "$B/app" > "$L/server.log" 2>&1 & echo $! > $R/pid ); for i in $(seq 20); do curl -s -o /dev/null -A Mozilla/5.0 http://127.0.0.1:3000/health && break; sleep 1; done
J=$R/jar; H=http://127.0.0.1:3000
g(){ echo "GET $1 $(curl -s -b $J -c $J -o $R/b -m 10 -A Mozilla/5.0 -w '%{http_code} %{redirect_url} %{size_download}' $H$1) $(grep -o '<title>[^<]*' $R/b | head -1)"; }
tok(){ awk '$6=="rullst_csrf"{print $7}' $J; }
p(){ u=$1; shift; echo "POST $u $(curl -s -b $J -c $J -o $R/b -m 20 -A Mozilla/5.0 "$@" --data-urlencode "_token=$(tok)" -w '%{http_code} %{redirect_url}' $H$u) $(sed 's/<[^>]*>//g' $R/b | tr -s ' \n' ' ' | cut -c1-160)"; }
ALL="/ /login /register /dashboard /products /billing /pricing /account/security /sessions /password/change /privacy /privacy/personalization /privacy/export /nexus /studio /manifest.webmanifest /sw.js /offline /auth/github /auth/google /auth/microsoft /nope"
echo "== anonymous"; for u in $ALL; do g $u; done
g /register; p /register -d name=Ana -d email=ana@example.com -d password=Str0ng-Passw0rd-xyz -d password_confirmation=Str0ng-Passw0rd-xyz
echo "== signed in"; for u in $ALL; do g $u; done
g /dashboard; grep -o '<form.*</form>' $R/b | head -3 | cut -c1-600; grep -oE 'name="[a-z_]+"' $R/b | sort -u | tr '\n' ' '
CH=$(grep -oE 'name="challenge"[^>]*value="[^"]*"|value="[^"]*"[^>]*name="challenge"' $R/b | grep -oE 'value="[^"]*"' | cut -d'"' -f2)
echo "ch len ${#CH}"
for i in 1 2 3 4 5 6 7 8 9; do p /dashboard -d "challenge=$CH" -d answer=meets_threshold | cut -c1-90; done
p /logout; g /dashboard
for i in $(seq 13); do p /login -d email=ana@example.com -d password=wrong | cut -c1-80; done
echo "github starts"; for i in $(seq 25); do curl -s -o /dev/null -A Mozilla/5.0 -w '%{http_code} ' $H/auth/${OA}; done; echo
kill -TERM $(cat $R/pid); sleep 2; echo "== server"; grep -v -- '-> [234]' "$L/server.log" | head -40 | cut -c1-240
echo "== production"; APP_KEY=$(openssl rand -hex 32) RULLST_ENV=production timeout 10 "$B/app" 2>&1 | head -20 | cut -c1-260
env -u GITHUB_CLIENT_ID -u GITHUB_CLIENT_SECRET RULLST_ENV=production timeout 10 "$B/app" 2>&1 | head -20 | cut -c1-260
echo GEN-DONE
