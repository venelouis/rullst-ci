export DB='sqlite' OA='x' NEWARGS='--blueprint blank --database sqlite' G='auth'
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
cat >> src/main.rs <<'RS'

#[cfg(test)]
mod hash_probe { #[test] fn json() { let user = crate::models::user::User { password_hash: Some("ARGON-HASH-MARK".into()), ..Default::default() }; println!("USERJSON {}", user.to_json()); } }
RS
cargo test hash_probe -- --nocapture 2>&1 | tail -20
echo GEN-DONE
