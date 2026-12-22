
set +e; python3 .github/check-messaging-redis.py > o 2>&1; rc=$?; grep -E "^test |rror" o; grep -A8 panicked o
git show v13.1.0-rc.1:rullst-messaging/Cargo.toml >/dev/null 2>&1; exit $rc
